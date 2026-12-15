// 2026-12-14：从 desktop.rs 拆出原生窗口布局、全屏休息遮罩、锁屏、贴边检测与透明区动态点击穿透。
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Mutex,
};
use tauri::{Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

use super::{error, new_hidden_command};

// 2026-12-01：记录全屏休息遮罩是否处于激活态，激活期间隐藏主窗口并阻止 layout 重新浮现，解锁后自动恢复。
pub static OVERLAY_ACTIVE: AtomicBool = AtomicBool::new(false);
static MAIN_HIDDEN_BY_OVERLAY: AtomicBool = AtomicBool::new(false);
// 2026-12-15：屏蔽程序自身 fit_window 调整尺寸/坐标期间触发的伪 WindowEvent::Moved，并串联拖拽松手防抖（单线程守卫零线程风暴）。
static FITTING_WINDOW: AtomicBool = AtomicBool::new(false);
static SETTLE_RUNNING: AtomicBool = AtomicBool::new(false);
static MOVE_SEQ: AtomicU64 = AtomicU64::new(0);
static LAST_DOCK_EDGE: Mutex<Option<&'static str>> = Mutex::new(None);

#[cfg(target_os = "macos")]
fn is_left_mouse_button_down() -> bool {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceButtonState(state_id: i32, button: u32) -> bool;
    }
    const K_CG_EVENT_SOURCE_STATE_HID_SYSTEM_STATE: i32 = 1;
    const K_CG_MOUSE_BUTTON_LEFT: u32 = 0;
    unsafe { CGEventSourceButtonState(K_CG_EVENT_SOURCE_STATE_HID_SYSTEM_STATE, K_CG_MOUSE_BUTTON_LEFT) }
}

#[cfg(target_os = "windows")]
fn is_left_mouse_button_down() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(v_key: i32) -> i16;
    }
    const VK_LBUTTON: i32 = 0x01;
    unsafe { (GetAsyncKeyState(VK_LBUTTON) as u16 & 0x8000) != 0 }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn is_left_mouse_button_down() -> bool {
    false
}

#[derive(Clone, Copy, Debug)]
struct ScreenBounds {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
    scale: f64,
}

impl ScreenBounds {
    fn from_monitor(monitor: &tauri::Monitor) -> Self {
        let mon_pos = *monitor.position();
        let mon_size = *monitor.size();
        let area = monitor.work_area();
        Self {
            // 2026-12-15：左右边采用显示器真实物理边界（悬浮桌宠紧贴屏幕边框，避免因 Dock/保留区悬空）；顶/底边沿用工作区以避开菜单栏。
            left: mon_pos.x,
            right: mon_pos.x + mon_size.width as i32,
            top: area.position.y,
            bottom: area.position.y + area.size.height as i32,
            scale: monitor.scale_factor().max(1.0),
        }
    }
}

fn compute_dock_edge(
    pos_x: i32,
    pos_y: i32,
    win_w: u32,
    bounds: ScreenBounds,
    currently_docked: bool,
) -> Option<&'static str> {
    let thresh_pt = if currently_docked { 18.0 } else { 10.0 };
    let threshold = (thresh_pt * bounds.scale).round() as i32;
    let dist_left = pos_x - bounds.left;
    let dist_right = bounds.right - (pos_x + win_w as i32);
    let dist_top = pos_y - bounds.top;
    if dist_right <= threshold && dist_right <= dist_left && dist_right <= dist_top {
        Some("right")
    } else if dist_left <= threshold && dist_left <= dist_top {
        Some("left")
    } else if dist_top <= threshold {
        Some("top")
    } else {
        None
    }
}

fn compute_fit_position(
    old_x: i32,
    old_y: i32,
    old_w: u32,
    new_w: u32,
    new_h: u32,
    bounds: ScreenBounds,
    edge: Option<&'static str>,
) -> (i32, i32) {
    let min_x = bounds.left;
    let max_x = (bounds.right - new_w as i32).max(min_x);
    let min_y = bounds.top;
    let max_y = (bounds.bottom - new_h as i32).max(min_y);

    let dist_left = old_x - bounds.left;
    let dist_right = bounds.right - (old_x + old_w as i32);

    let raw_x = match edge {
        Some("left") => min_x,
        Some("right") => max_x,
        Some("top") => old_x + (old_w as i32 - new_w as i32) / 2,
        _ if dist_left < dist_right => old_x,
        _ => old_x + old_w as i32 - new_w as i32,
    };
    let raw_y = match edge {
        Some("top") => min_y,
        _ => old_y,
    };
    (raw_x.clamp(min_x, max_x), raw_y.clamp(min_y, max_y))
}

// 2026-12-14：前端上报的交互命中矩形（窗口内逻辑 CSS 像素），用于透明区域自动点击穿透，避免小羊周围空白遮挡背后窗口点击。
#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct HitRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl HitRect {
    pub fn contains(&self, px: f64, py: f64, pad: f64) -> bool {
        self.width > 0.0
            && self.height > 0.0
            && px >= self.x - pad
            && px <= self.x + self.width + pad
            && py >= self.y - pad
            && py <= self.y + self.height + pad
    }
}

#[derive(Default)]
pub struct HitRegionTracker {
    pub regions: Vec<HitRect>,
    pub passthrough_enabled: bool,
    pub last_ignored: bool,
}

pub struct HitRegionsState(pub Mutex<HitRegionTracker>);

// 2026-12-14：评估当前系统光标是否落在透明空白区，并仅在状态变化时切换窗口 set_ignore_cursor_events。
pub fn sync_click_through(app: &tauri::AppHandle) {
    if OVERLAY_ACTIVE.load(Ordering::SeqCst) {
        return;
    }
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    if !win.is_visible().unwrap_or(false) {
        return;
    }
    let state = app.state::<HitRegionsState>();
    let (passthrough, regions, was_ignored) = {
        let Ok(guard) = state.0.lock() else {
            return;
        };
        (
            guard.passthrough_enabled,
            guard.regions.clone(),
            guard.last_ignored,
        )
    };

    let should_ignore = if !passthrough || regions.is_empty() {
        false
    } else if let (Ok(cursor), Ok(outer), Ok(size), Ok(scale)) = (
        win.cursor_position(),
        win.outer_position(),
        win.inner_size(),
        win.scale_factor(),
    ) {
        let s = scale.max(1.0);
        let lx = (cursor.x - outer.x as f64) / s;
        let ly = (cursor.y - outer.y as f64) / s;
        let win_w = size.width as f64 / s;
        let win_h = size.height as f64 / s;
        if lx < 0.0 || ly < 0.0 || lx > win_w || ly > win_h {
            // 光标在窗口外时保持穿透态，避免刚移入透明边角的一帧抢走背后点击。
            true
        } else {
            // 已经处于可交互态时给 2px 滞回缓冲，避免悬停边缘与拖动起手抖动。
            let pad = if was_ignored { 0.0 } else { 2.0 };
            !regions.iter().any(|r| r.contains(lx, ly, pad))
        }
    } else {
        false
    };

    if should_ignore != was_ignored {
        if win.set_ignore_cursor_events(should_ignore).is_ok() {
            if let Ok(mut guard) = state.0.lock() {
                guard.last_ignored = should_ignore;
            }
        }
    }
}

pub fn is_fitting_window() -> bool {
    FITTING_WINDOW.load(Ordering::SeqCst)
}

fn resolve_restored_position(
    saved: Option<(i32, i32, u32)>,
    win_size: (u32, u32),
    monitors: &[ScreenBounds],
    primary: ScreenBounds,
) -> (i32, i32) {
    let (win_w, win_h) = win_size;
    let fallback = || {
        let pad_x = (24.0 * primary.scale).round() as i32;
        let pad_y = (16.0 * primary.scale).round() as i32;
        let x = (primary.right - win_w as i32 - pad_x).max(primary.left);
        let y = (primary.top + pad_y).min((primary.bottom - win_h as i32).max(primary.top));
        (x, y)
    };
    let Some((sx, sy, sw)) = saved else {
        return fallback();
    };
    let cx = sx + (sw.max(1) as i32) / 2;
    let cy = sy + (win_h.max(1) as i32) / 2;
    let matched = monitors
        .iter()
        .copied()
        .find(|m| cx >= m.left && cx <= m.right && cy >= m.top && cy <= m.bottom);
    let Some(m) = matched else {
        return fallback();
    };
    let dist_left = (sx - m.left).abs();
    let dist_right = (m.right - (sx + sw as i32)).abs();
    let raw_x = if dist_left <= dist_right {
        sx
    } else {
        sx + sw as i32 - win_w as i32
    };
    let max_x = (m.right - win_w as i32).max(m.left);
    let max_y = (m.bottom - win_h as i32).max(m.top);
    (raw_x.clamp(m.left, max_x), sy.clamp(m.top, max_y))
}

// 2026-12-15：启动恢复窗口坐标时校验是否仍在当前已连接显示器内；外接屏拔掉或越界时自动安全落回主屏右上角。
pub fn restore_window_position(
    window: &tauri::WebviewWindow,
    saved: Option<(i32, i32, u32)>,
) -> Result<(), String> {
    let size = window.inner_size().map_err(error)?;
    let primary_mon = window
        .primary_monitor()
        .map_err(error)?
        .or(window.current_monitor().map_err(error)?);
    let Some(primary_mon) = primary_mon else {
        return Ok(());
    };
    let primary = ScreenBounds::from_monitor(&primary_mon);
    let monitors: Vec<ScreenBounds> = window
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(ScreenBounds::from_monitor)
        .collect();
    let all = if monitors.is_empty() {
        vec![primary]
    } else {
        monitors
    };
    let (x, y) = resolve_restored_position(saved, (size.width, size.height), &all, primary);
    FITTING_WINDOW.store(true, Ordering::SeqCst);
    let res = window
        .set_position(PhysicalPosition::new(x, y))
        .map_err(error);
    FITTING_WINDOW.store(false, Ordering::SeqCst);
    res
}
// 2026-12-01：原生系统锁屏（macOS 优先 SACLockScreenImmediate 兜底 pmset，Windows 调用 LockWorkStation）。
pub fn lock_screen_now() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::{c_char, c_int, c_void, CStr};
        unsafe extern "C" {
            fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
            fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        }
        const RTLD_LAZY: c_int = 0x1;
        let path = CStr::from_bytes_with_nul(
            b"/System/Library/PrivateFrameworks/login.framework/Versions/Current/login\0",
        )
        .unwrap();
        let sym = CStr::from_bytes_with_nul(b"SACLockScreenImmediate\0").unwrap();
        unsafe {
            let handle = dlopen(path.as_ptr(), RTLD_LAZY);
            if !handle.is_null() {
                let ptr = dlsym(handle, sym.as_ptr());
                if !ptr.is_null() {
                    let func: extern "C" fn() = std::mem::transmute(ptr);
                    func();
                    return Ok(());
                }
            }
        }
        let status = new_hidden_command("/usr/bin/pmset")
            .arg("displaysleepnow")
            .status()
            .map_err(|e| format!("无法锁定屏幕：{e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("系统锁屏命令执行失败".into())
        }
    }
    #[cfg(target_os = "windows")]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn LockWorkStation() -> i32;
        }
        if unsafe { LockWorkStation() } != 0 {
            Ok(())
        } else {
            Err("Windows 锁屏调用失败".into())
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Err("当前系统暂不支持强制锁屏".into())
    }
}

// 2026-12-01：macOS 将全屏休息遮罩提升至 NSScreenSaverWindowLevel(1000)，盖过菜单栏、Dock 与普通置顶浮窗。
// 2026-12-02：AppKit 的 NSWindow.setLevel 与 orderFrontRegardless 必须在主线程执行，通过 run_on_main_thread 避免后台计时线程触发 SIGTRAP 崩溃。
#[cfg(target_os = "macos")]
fn elevate_overlay_window(app: &tauri::AppHandle, label: String, focus: bool) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        use std::ffi::{c_char, c_void, CStr};
        #[link(name = "objc")]
        unsafe extern "C" {
            fn sel_registerName(name: *const c_char) -> *mut c_void;
            fn objc_msgSend();
        }
        if !OVERLAY_ACTIVE.load(Ordering::SeqCst) {
            return;
        }
        if let Some(win) = handle.get_webview_window(&label) {
            if let Ok(ns_win) = win.ns_window() {
                let set_level_sel = CStr::from_bytes_with_nul(b"setLevel:\0").unwrap();
                let order_front_sel = CStr::from_bytes_with_nul(b"orderFrontRegardless\0").unwrap();
                unsafe {
                    let sel = sel_registerName(set_level_sel.as_ptr());
                    let set_level: extern "C" fn(*mut c_void, *mut c_void, isize) =
                        std::mem::transmute(objc_msgSend as *const ());
                    set_level(ns_win, sel, 1000);

                    let front_sel = sel_registerName(order_front_sel.as_ptr());
                    let order_front: extern "C" fn(*mut c_void, *mut c_void) =
                        std::mem::transmute(objc_msgSend as *const ());
                    order_front(ns_win, front_sel);
                }
            }
            if focus {
                let _ = win.set_focus();
            }
        }
    });
}

fn destroy_break_overlay_windows(app: &tauri::AppHandle) {
    for (label, win) in app.webview_windows() {
        if label.starts_with("break-overlay-") {
            let _ = win.destroy();
        }
    }
}

// 2026-12-01：关闭全部全屏休息遮罩窗口（采用 destroy 跳过防误关拦截），并恢复被遮罩隐藏的主窗口。
pub fn close_break_overlays(app: &tauri::AppHandle) {
    destroy_break_overlay_windows(app);
    OVERLAY_ACTIVE.store(false, Ordering::SeqCst);
    if MAIN_HIDDEN_BY_OVERLAY.swap(false, Ordering::SeqCst) {
        if let Some(main) = app.get_webview_window("main") {
            let _ = main.show();
        }
    }
}

// 2026-12-01：在全部连接的显示器上铺开高优先级柔光休息遮罩窗口，期间隐藏主桌宠/专注条避免叠加在遮罩之上。
pub fn open_break_overlays(app: &tauri::AppHandle, preview: bool) -> Result<(), String> {
    destroy_break_overlay_windows(app);
    OVERLAY_ACTIVE.store(true, Ordering::SeqCst);
    if let Some(main) = app.get_webview_window("main") {
        if main.is_visible().unwrap_or(false) {
            MAIN_HIDDEN_BY_OVERLAY.store(true, Ordering::SeqCst);
            let _ = main.hide();
        }
    }
    let build_res = (|| -> Result<(), String> {
        let mut monitors = app.available_monitors().map_err(error)?;
        if monitors.is_empty() {
            if let Some(m) = app.primary_monitor().map_err(error)? {
                monitors.push(m);
            }
        }
        let url = if preview {
            "index.html?overlay=break&preview=1"
        } else {
            "index.html?overlay=break"
        };
        for (idx, mon) in monitors.into_iter().enumerate() {
            let scale = mon.scale_factor();
            let pos = *mon.position();
            let size = *mon.size();
            let w = (size.width as f64 / scale).max(320.0);
            let h = (size.height as f64 / scale).max(240.0);
            let x = pos.x as f64 / scale;
            let y = pos.y as f64 / scale;
            let label = format!("break-overlay-{idx}");
            let builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::App(url.into()))
                .title("羊小隅 · 休息一下")
                .decorations(false)
                .transparent(true)
                .always_on_top(true)
                .skip_taskbar(true)
                .visible_on_all_workspaces(true)
                .resizable(false)
                .shadow(false)
                .position(x, y)
                .inner_size(w, h)
                .visible(true);
            let win = builder.build().map_err(error)?;
            let _ = win.set_position(pos);
            let _ = win.set_size(size);
            #[cfg(target_os = "macos")]
            elevate_overlay_window(app, label, idx == 0);
            #[cfg(not(target_os = "macos"))]
            if idx == 0 {
                let _ = win.set_focus();
            }
        }
        Ok(())
    })();
    if build_res.is_err() {
        close_break_overlays(app);
    }
    build_res
}

// 2026-12-07：计算主窗口当前是否贴靠屏幕左/右边缘（2026-12-15 升级为物理左右边界 + 顶边三向磁吸与 10pt/18pt 滞回阈值）。
pub fn detect_dock_edge(window: &tauri::WebviewWindow) -> Option<&'static str> {
    let pos = window.outer_position().ok()?;
    let size = window.inner_size().ok()?;
    let monitor = window
        .current_monitor()
        .ok()?
        .or_else(|| window.primary_monitor().ok()?)?;
    let bounds = ScreenBounds::from_monitor(&monitor);
    let was_docked = LAST_DOCK_EDGE.lock().ok().and_then(|g| *g).is_some();
    compute_dock_edge(pos.x, pos.y, size.width, bounds, was_docked)
}

fn set_and_emit_dock_edge(app: &tauri::AppHandle, edge: Option<&'static str>) {
    let changed = LAST_DOCK_EDGE
        .lock()
        .ok()
        .map(|mut g| {
            let diff = *g != edge;
            *g = edge;
            diff
        })
        .unwrap_or(true);
    if changed {
        let _ = app.emit("dock-edge", edge);
    }
}

pub fn sync_and_get_dock_edge(window: &tauri::WebviewWindow) -> Option<&'static str> {
    let edge = detect_dock_edge(window);
    if let Ok(mut g) = LAST_DOCK_EDGE.lock() {
        *g = edge;
    }
    edge
}

// 2026-12-15：处理用户拖拽移动事件——拖离边缘立刻还原完整小羊；拖向边缘则等待鼠标松开且坐标稳定后再吸附收缩，彻底避免与原生拖拽循环抢位置。
pub fn on_main_window_moved(app: &tauri::AppHandle, window: &tauri::WebviewWindow) {
    if FITTING_WINDOW.load(Ordering::SeqCst) {
        return;
    }
    let was_docked = LAST_DOCK_EDGE.lock().ok().and_then(|g| *g).is_some();
    let current_edge = detect_dock_edge(window);

    // 已经贴边但用户拖离边缘：零延迟立刻脱吸还原完整小羊。
    if was_docked && current_edge.is_none() {
        set_and_emit_dock_edge(app, None);
    }

    MOVE_SEQ.fetch_add(1, Ordering::SeqCst);
    if SETTLE_RUNNING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        // 等待用户松开鼠标左键且窗口停止移动至少 110ms 后再执行磁吸收缩。
        loop {
            let observed = MOVE_SEQ.load(Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(70));
            if MOVE_SEQ.load(Ordering::SeqCst) != observed || is_left_mouse_button_down() {
                continue;
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
            if MOVE_SEQ.load(Ordering::SeqCst) == observed && !is_left_mouse_button_down() {
                break;
            }
        }
        SETTLE_RUNNING.store(false, Ordering::SeqCst);
        let Some(w) = handle.get_webview_window("main") else {
            return;
        };
        if FITTING_WINDOW.load(Ordering::SeqCst) {
            return;
        }
        let settled_edge = detect_dock_edge(&w);
        set_and_emit_dock_edge(&handle, settled_edge);
        // 若确实靠边，立刻把当前窗口紧贴对齐到对应边缘，确保后续缩成小 Icon 严丝合缝。
        if settled_edge.is_some() {
            if let (Ok(size), Ok(scale)) = (w.inner_size(), w.scale_factor()) {
                let s = scale.max(1.0);
                let _ = fit_window(&w, size.width as f64 / s, size.height as f64 / s);
            }
        }
    });
}

// 2026-12-15：按当前贴边方向智能锚定（左贴锚左物理边、右贴锚右物理边、顶贴居中锚顶），全程加 FITTING_WINDOW 守卫避免伪 Moved 干扰。
pub fn fit_window(window: &tauri::WebviewWindow, width: f64, height: f64) -> Result<(), String> {
    let old = window.outer_position().map_err(error)?;
    let old_size = window.inner_size().map_err(error)?;
    let monitor = window
        .current_monitor()
        .map_err(error)?
        .or(window.primary_monitor().map_err(error)?)
        .ok_or("未找到可用显示器")?;
    let bounds = ScreenBounds::from_monitor(&monitor);
    let max_w = (bounds.right - bounds.left).max(1) as u32;
    let max_h = (bounds.bottom - bounds.top).max(1) as u32;
    let w = ((width * bounds.scale).round() as u32).min(max_w).max(1);
    let h = ((height * bounds.scale).round() as u32).min(max_h).max(1);

    let edge = LAST_DOCK_EDGE
        .lock()
        .ok()
        .and_then(|g| *g)
        .or_else(|| compute_dock_edge(old.x, old.y, old_size.width, bounds, false));
    let (x, y) = compute_fit_position(old.x, old.y, old_size.width, w, h, bounds, edge);

    FITTING_WINDOW.store(true, Ordering::SeqCst);
    let res = (|| -> Result<(), String> {
        if old_size.width != w || old_size.height != h {
            window.set_size(PhysicalSize::new(w, h)).map_err(error)?;
        }
        if old.x != x || old.y != y {
            window
                .set_position(PhysicalPosition::new(x, y))
                .map_err(error)?;
        }
        Ok(())
    })();
    FITTING_WINDOW.store(false, Ordering::SeqCst);
    res
}

pub fn show(app: &tauri::AppHandle) {
    if OVERLAY_ACTIVE.load(Ordering::SeqCst) {
        if let Some(overlay) = app.get_webview_window("break-overlay-0") {
            let _ = overlay.set_focus();
        }
        return;
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_ignore_cursor_events(false);
        if let Ok(mut guard) = app.state::<HitRegionsState>().0.lock() {
            guard.last_ignored = false;
        }
        let _ = w.show();
        let _ = w.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::{
        compute_dock_edge, compute_fit_position, resolve_restored_position, HitRect, ScreenBounds,
    };

    // 2026-12-14：校验点击穿透热区命中与滞回缓冲边界，防止空矩形或透明边缘误吞背后窗口点击。
    #[test]
    fn hit_rect_contains_handles_padding_and_empty_bounds() {
        let rect = HitRect {
            x: 20.0,
            y: 16.0,
            width: 96.0,
            height: 88.0,
        };
        assert!(rect.contains(20.0, 16.0, 0.0));
        assert!(rect.contains(116.0, 104.0, 0.0));
        assert!(!rect.contains(19.0, 16.0, 0.0));
        assert!(rect.contains(18.5, 16.0, 2.0));
        assert!(!rect.contains(17.5, 16.0, 2.0));

        let empty = HitRect {
            x: 10.0,
            y: 10.0,
            width: 0.0,
            height: 50.0,
        };
        assert!(!empty.contains(10.0, 20.0, 2.0));
    }

    // 2026-12-15：校验严格 10pt 贴边阈值与物理右边紧贴锚定，防止未贴边提前吸附或收缩后悬空。
    #[test]
    fn dock_edge_uses_tight_threshold_and_pins_flush_to_physical_edge() {
        let bounds = ScreenBounds {
            left: 0,
            right: 3024,
            top: 74,
            bottom: 1964,
            scale: 2.0,
        };
        // 距离物理右边 40px (20pt) 时不应提前触发吸附
        assert_eq!(compute_dock_edge(3024 - 280 - 40, 400, 280, bounds, false), None);
        // 真正贴近物理右边 16px (8pt <= 10pt) 时触发右侧吸附
        assert_eq!(
            compute_dock_edge(3024 - 280 - 16, 400, 280, bounds, false),
            Some("right")
        );
        // 收缩成 96px (48pt) 贴边小图标时，必须 0px 紧贴物理右边（3024 - 96 = 2928）
        let (x, y) = compute_fit_position(3024 - 280 - 16, 400, 280, 96, 112, bounds, Some("right"));
        assert_eq!(x, 3024 - 96);
        assert_eq!(y, 400);

        // 贴顶边时横向居中并紧贴菜单栏下方 top=74
        let (tx, ty) = compute_fit_position(1200, 82, 280, 112, 92, bounds, Some("top"));
        assert_eq!(tx, 1200 + (280 - 112) / 2);
        assert_eq!(ty, 74);
    }

    // 2026-12-15：校验外接显示器拔插坐标兜底——副屏仍在时保留位置，拔掉副屏时自动回退主屏右上角。
    #[test]
    fn restore_position_falls_back_to_primary_when_external_monitor_unplugged() {
        let primary = ScreenBounds {
            left: 0,
            right: 3024,
            top: 74,
            bottom: 1964,
            scale: 2.0,
        };
        let secondary = ScreenBounds {
            left: 3024,
            right: 6864,
            top: 0,
            bottom: 2160,
            scale: 2.0,
        };
        // 1. 副屏在线时保留上次在副屏左边缘的位置
        let (sx, sy) = resolve_restored_position(
            Some((3024, 500, 96)),
            (296, 252),
            &[primary, secondary],
            primary,
        );
        assert_eq!(sx, 3024);
        assert_eq!(sy, 500);

        // 2. 拔掉副屏后，原坐标 3024+ 越界，自动安全落回主屏右上角
        let (fx, fy) = resolve_restored_position(
            Some((3024, 500, 96)),
            (296, 252),
            &[primary],
            primary,
        );
        assert_eq!(fx, 3024 - 296 - 48);
        assert_eq!(fy, 74 + 32);
    }
}
