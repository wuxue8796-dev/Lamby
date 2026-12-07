// 2026-12-01：接入外部任务通知 Socket、Herdr 状态轮询与配置指令。
// 2026-11-30：原生窗口、托盘与后台计时；形象切换不影响业务状态。
use crate::integrations::{
    self, AgentActivity, ExternalAlert, IntegrationConfig, IntegrationStatus,
};
use crate::store::{Action, Snapshot, Store};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    io::{BufRead, BufReader, Read},
    path::PathBuf,
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Duration,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindowBuilder,
    WindowEvent,
};
use tauri_plugin_notification::NotificationExt;
// 2026-12-01：Windows 后台子进程隐藏控制台窗口，避免轮询 Herdr/语音合成时闪烁黑框。
fn new_hidden_command<S: AsRef<std::ffi::OsStr>>(program: S) -> Command {
    #[cfg_attr(not(target_os = "windows"), allow(unused_mut))]
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

// 2026-11-30：系统离线发音只接收用户选择的词条，参数与正文分离。
static SPEECH: Mutex<Option<std::process::Child>> = Mutex::new(None);
#[tauri::command]
fn speak(text: String) -> Result<(), String> {
    if text.trim().is_empty() || text.chars().count() > 3000 {
        return Err("请选择不超过 3000 字的英文".into());
    }
    #[cfg(target_os = "macos")]
    {
        use std::io::Write;
        let mut active = SPEECH.lock().map_err(error)?;
        if let Some(mut child) = active.take() {
            if child.try_wait().map_err(error)?.is_none() {
                let _ = child.kill();
            }
            let _ = child.wait();
        }
        let mut child = new_hidden_command("/usr/bin/say")
            .args(["-v", "Samantha", "-r", "155"])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("发音暂不可用，请检查系统英文语音：{e}"))?;
        child
            .stdin
            .take()
            .ok_or("无法连接系统语音")?
            .write_all(text.as_bytes())
            .map_err(error)?;
        *active = Some(child);
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        use std::io::Write;
        let mut active = SPEECH.lock().map_err(error)?;
        if let Some(mut child) = active.take() {
            if child.try_wait().map_err(error)?.is_none() {
                let _ = child.kill();
            }
            let _ = child.wait();
        }
        // 2026-12-01：Windows 通过标准输入向 System.Speech 传词条，避免命令注入并隐藏控制台。
        let mut child = new_hidden_command("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Speak([Console]::In.ReadToEnd())",
            ])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("发音暂不可用，请检查系统语音服务：{e}"))?;
        child
            .stdin
            .take()
            .ok_or("无法连接系统语音")?
            .write_all(text.as_bytes())
            .map_err(error)?;
        *active = Some(child);
        Ok(())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Err("当前版本的离线发音支持 macOS 与 Windows".into())
    }
}
pub struct Backend(pub Mutex<Store>);
pub struct ExternalAlerts(pub Mutex<VecDeque<ExternalAlert>>);
// 2026-12-03：保留最近 30 条外部任务提醒历史，气泡点掉后仍可在面板中回看。
pub struct ExternalAlertHistory(pub Mutex<VecDeque<ExternalAlert>>);
// 2026-12-03：托管实时运行中的 AI Agent 活跃态（Herdr 实时快照 + CLI working 临时会话），驱动小羊绿呼吸点。
pub struct AgentActivityState(pub Mutex<AgentActivityTracker>);
#[derive(Default)]
pub struct AgentActivityTracker {
    herdr: AgentActivity,
    cli_working: HashMap<String, (String, u64)>,
    last_emitted: AgentActivity,
}
impl AgentActivityTracker {
    fn snapshot(&mut self, now_ms: u64) -> AgentActivity {
        self.cli_working
            .retain(|_, (_, exp)| *exp > now_ms);
        let mut working_count = self.herdr.working_count + self.cli_working.len();
        let mut working_apps = self.herdr.working_apps.clone();
        for (app, _) in self.cli_working.values() {
            if !working_apps.contains(app) {
                working_apps.push(app.clone());
            }
        }
        if working_count == 0 {
            working_apps.clear();
        }
        working_count = working_count.min(99);
        AgentActivity {
            working_count,
            working_apps,
        }
    }
}
pub struct IntegrationState(pub Mutex<IntegrationConfig>);
pub struct DoneDeduperState(pub Mutex<integrations::DoneDeduper>);

fn now_epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
#[derive(Serialize, Deserialize)]
struct SavedWindow {
    x: i32,
    y: i32,
    width: u32,
}
fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn app_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(error)
}
#[tauri::command]
fn get_snapshot(state: State<'_, Backend>) -> Result<Snapshot, String> {
    state.0.lock().map_err(error)?.snapshot(Local::now())
}
// 2026-12-01：原生系统锁屏（macOS 优先 SACLockScreenImmediate 兜底 pmset，Windows 调用 LockWorkStation）。
fn lock_screen_now() -> Result<(), String> {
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

// 2026-12-01：记录全屏休息遮罩是否处于激活态，激活期间隐藏主窗口并阻止 layout 重新浮现，解锁后自动恢复。
static OVERLAY_ACTIVE: AtomicBool = AtomicBool::new(false);
static MAIN_HIDDEN_BY_OVERLAY: AtomicBool = AtomicBool::new(false);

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
fn close_break_overlays(app: &tauri::AppHandle) {
    destroy_break_overlay_windows(app);
    OVERLAY_ACTIVE.store(false, Ordering::SeqCst);
    if MAIN_HIDDEN_BY_OVERLAY.swap(false, Ordering::SeqCst) {
        if let Some(main) = app.get_webview_window("main") {
            let _ = main.show();
        }
    }
}

// 2026-12-01：在全部连接的显示器上铺开高优先级柔光休息遮罩窗口，期间隐藏主桌宠/专注条避免叠加在遮罩之上。
fn open_break_overlays(app: &tauri::AppHandle, preview: bool) -> Result<(), String> {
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

#[tauri::command]
fn preview_break_overlay(app: tauri::AppHandle) -> Result<(), String> {
    open_break_overlays(&app, true)
}

#[tauri::command]
fn close_break_overlay(app: tauri::AppHandle) -> Result<(), String> {
    close_break_overlays(&app);
    Ok(())
}

// 2026-12-03：按语言构建系统托盘菜单，并在切换语言时同步更新。
fn build_tray_menu(app: &tauri::AppHandle, lang: &str) -> Result<Menu<tauri::Wry>, tauri::Error> {
    let entries = if lang == "en" {
        [
            ("show", "Show Lamby"),
            ("hide", "Hide Lamby"),
            ("quick_focus", "Quick Focus"),
            ("dnd", "Toggle DND (1 hour)"),
            ("skin", "Switch Pixel / Typing Sheep"),
            ("mode", "Switch Pet / Capsule"),
            ("reminders", "Pause / Resume Hydration"),
            ("settings", "Settings"),
            ("quit", "Quit Lamby"),
        ]
    } else {
        [
            ("show", "显示羊小隅"),
            ("hide", "隐藏小羊"),
            ("quick_focus", "快速专注（一键计时）"),
            ("dnd", "切换会议免打扰（1 小时）"),
            ("skin", "切换像素羊 / 敲键盘羊"),
            ("mode", "切换桌宠 / 胶囊"),
            ("reminders", "暂停 / 恢复喝水提醒"),
            ("settings", "设置"),
            ("quit", "退出羊小隅"),
        ]
    };
    let mut items = Vec::with_capacity(entries.len());
    for (name, title) in entries {
        items.push(MenuItem::with_id(app, name, title, true, None::<&str>)?);
    }
    let refs: Vec<&dyn tauri::menu::IsMenuItem<_>> = items
        .iter()
        .map(|i| i as &dyn tauri::menu::IsMenuItem<_>)
        .collect();
    Menu::with_items(app, &refs)
}

#[tauri::command]
fn dispatch(
    app: tauri::AppHandle,
    state: State<'_, Backend>,
    action: Action,
) -> Result<Snapshot, String> {
    let (snapshot, trigger, lang_changed) = {
        let mut store = state.0.lock().map_err(error)?;
        let prev_lang = store.settings.language.clone();
        store.dispatch(action, Local::now())?;
        if let Some(w) = app.get_webview_window("main") {
            w.set_always_on_top(store.settings.always_on_top)
                .map_err(error)?;
        }
        crate::keyboard::set_enabled(store.settings.keyboard_reaction);
        if store.settings.keyboard_reaction {
            crate::keyboard::start_if_allowed(&app);
        }
        // 2026-12-07：同步全局快捷键启用状态。
        crate::hotkeys::set_enabled(store.settings.global_shortcuts);
        let trigger = store.take_focus_end_trigger();
        let lang_changed = store.settings.language != prev_lang;
        let snapshot = store.snapshot(Local::now())?;
        (snapshot, trigger, lang_changed)
    };
    if lang_changed {
        if let Some(tray) = app.tray_by_id("lamby-tray") {
            if let Ok(menu) = build_tray_menu(&app, &snapshot.settings.language) {
                let _ = tray.set_menu(Some(menu));
            }
        }
    }
    app.emit("snapshot", &snapshot).map_err(error)?;
    match trigger.as_deref() {
        Some("lock_screen") => lock_screen_now()?,
        Some("overlay") => open_break_overlays(&app, false)?,
        _ => {
            if snapshot
                .focus
                .as_ref()
                .is_none_or(|f| f.kind != "break" || f.phase == "finished")
            {
                close_break_overlays(&app);
            }
        }
    }
    Ok(snapshot)
}
#[tauri::command]
fn export_backup(state: State<'_, Backend>, path: String) -> Result<(), String> {
    if !path.ends_with(".json") {
        return Err("备份文件请使用 .json 后缀".into());
    }
    let text = state.0.lock().map_err(error)?.export_backup()?;
    std::fs::write(path, text).map_err(error)
}
#[tauri::command]
fn import_backup(
    app: tauri::AppHandle,
    state: State<'_, Backend>,
    path: String,
) -> Result<Snapshot, String> {
    let metadata = std::fs::metadata(&path).map_err(error)?;
    if metadata.len() > 20 * 1024 * 1024 {
        return Err("备份超过 20MB，请检查文件是否正确".into());
    }
    let text = std::fs::read_to_string(path).map_err(error)?;
    let mut s = state.0.lock().map_err(error)?;
    s.import_backup(&text, Local::now())?;
    let v = s.snapshot(Local::now())?;
    app.emit("snapshot", &v).map_err(error)?;
    Ok(v)
}
#[tauri::command]
fn keyboard_permission(app: tauri::AppHandle, request: bool) -> bool {
    crate::keyboard::permission(&app, request)
}

fn reconcile_herdr_queue(
    app: &tauri::AppHandle,
    current: &[integrations::HerdrAgentState],
    emit_change: bool,
) -> Option<Vec<ExternalAlert>> {
    let changed = app
        .state::<ExternalAlerts>()
        .0
        .lock()
        .ok()
        .and_then(|mut q| {
            integrations::reconcile_herdr_alerts(&mut q, current)
                .then(|| q.iter().cloned().collect::<Vec<_>>())
        });
    if emit_change {
        if let Some(ref list) = changed {
            let _ = app.emit("external-alerts", list);
        }
    }
    changed
}

fn push_and_notify(
    app: &tauri::AppHandle,
    alert: ExternalAlert,
    send_os_notify: bool,
) -> Result<Vec<ExternalAlert>, String> {
    let history = {
        let state = app.state::<ExternalAlertHistory>();
        let mut h = state.0.lock().map_err(error)?;
        h.push_front(alert.clone());
        while h.len() > 30 {
            h.pop_back();
        }
        h.iter().cloned().collect::<Vec<_>>()
    };
    let _ = app.emit("external-alert-history", &history);
    let list = {
        let state = app.state::<ExternalAlerts>();
        let mut q = state.0.lock().map_err(error)?;
        integrations::push_alert(&mut q, alert.clone())
    };
    app.emit("external-alerts", &list).map_err(error)?;
    if send_os_notify {
        let notify_os = app
            .state::<Backend>()
            .0
            .lock()
            .map(|s| s.settings.notifications_enabled && !s.is_dnd_active(Local::now()))
            .unwrap_or(false);
        if notify_os {
            let body = if alert.body.is_empty() {
                "点击小羊气泡查看".to_string()
            } else {
                alert.body.clone()
            };
            let _ = app
                .notification()
                .builder()
                .title(&alert.title)
                .body(&body)
                .show();
        }
    }
    Ok(list)
}

#[tauri::command]
fn get_external_alerts(state: State<'_, ExternalAlerts>) -> Result<Vec<ExternalAlert>, String> {
    Ok(state.0.lock().map_err(error)?.iter().cloned().collect())
}

#[tauri::command]
fn dismiss_external_alert(
    app: tauri::AppHandle,
    state: State<'_, ExternalAlerts>,
    id: String,
) -> Result<Vec<ExternalAlert>, String> {
    let list: Vec<ExternalAlert> = {
        let mut q = state.0.lock().map_err(error)?;
        q.retain(|a| a.id != id);
        q.iter().cloned().collect()
    };
    app.emit("external-alerts", &list).map_err(error)?;
    Ok(list)
}

// 2026-12-03：一键清空当前所有外部气泡（保留最近历史记录供回看）。
#[tauri::command]
fn dismiss_all_external_alerts(
    app: tauri::AppHandle,
    state: State<'_, ExternalAlerts>,
) -> Result<Vec<ExternalAlert>, String> {
    {
        let mut q = state.0.lock().map_err(error)?;
        q.clear();
    }
    let empty: Vec<ExternalAlert> = Vec::new();
    app.emit("external-alerts", &empty).map_err(error)?;
    Ok(empty)
}

// 2026-12-03：读取与清空外部任务提醒历史记录。
#[tauri::command]
fn get_external_alert_history(
    state: State<'_, ExternalAlertHistory>,
) -> Result<Vec<ExternalAlert>, String> {
    Ok(state.0.lock().map_err(error)?.iter().cloned().collect())
}

// 2026-12-03：查询当前运行中的 AI Agent 摘要，并由辅助函数在变化时推送 agent-activity 事件。
#[tauri::command]
fn get_agent_activity(state: State<'_, AgentActivityState>) -> Result<AgentActivity, String> {
    Ok(state.0.lock().map_err(error)?.snapshot(now_epoch_ms()))
}

fn emit_agent_activity_if_changed(app: &tauri::AppHandle, next: AgentActivity) {
    let changed = app
        .state::<AgentActivityState>()
        .0
        .lock()
        .ok()
        .is_some_and(|mut t| {
            if t.last_emitted != next {
                t.last_emitted = next.clone();
                true
            } else {
                false
            }
        });
    if changed {
        let _ = app.emit("agent-activity", &next);
    }
}

fn update_herdr_activity(app: &tauri::AppHandle, herdr: AgentActivity) {
    let next = app
        .state::<AgentActivityState>()
        .0
        .lock()
        .ok()
        .map(|mut t| {
            t.herdr = herdr;
            t.snapshot(now_epoch_ms())
        });
    if let Some(activity) = next {
        emit_agent_activity_if_changed(app, activity);
    }
}

fn update_cli_working(app: &tauri::AppHandle, key: String, app_label: Option<String>) {
    let next = app
        .state::<AgentActivityState>()
        .0
        .lock()
        .ok()
        .map(|mut t| {
            let now_ms = now_epoch_ms();
            if let Some(label) = app_label {
                t.cli_working.insert(key, (label, now_ms + 5 * 60 * 1000));
            } else {
                t.cli_working.remove(&key);
            }
            t.snapshot(now_ms)
        });
    if let Some(activity) = next {
        emit_agent_activity_if_changed(app, activity);
    }
}

#[tauri::command]
fn clear_external_alert_history(
    app: tauri::AppHandle,
    state: State<'_, ExternalAlertHistory>,
) -> Result<Vec<ExternalAlert>, String> {
    {
        let mut h = state.0.lock().map_err(error)?;
        h.clear();
    }
    let empty: Vec<ExternalAlert> = Vec::new();
    app.emit("external-alert-history", &empty).map_err(error)?;
    Ok(empty)
}

// 2026-12-03：原生开机自启查询与设置入口。
#[tauri::command]
fn get_autostart() -> Result<bool, String> {
    crate::autostart::is_enabled()
}

#[tauri::command]
fn set_autostart(enabled: bool) -> Result<bool, String> {
    crate::autostart::set_enabled(enabled)
}

#[tauri::command]
fn focus_external_alert(
    app: tauri::AppHandle,
    alerts: State<'_, ExternalAlerts>,
    cfg: State<'_, IntegrationState>,
    id: String,
    terminal_id: String,
) -> Result<Vec<ExternalAlert>, String> {
    let custom = cfg.0.lock().map_err(error)?.custom_herdr_bin.clone();
    let home = integrations::user_home_dir();
    let path_env = std::env::var("PATH").ok();
    let bin = integrations::detect_herdr_bin(&custom, home.as_deref(), path_env.as_deref())
        .ok_or_else(|| "未找到 herdr-app 命令，请在设置中确认 Herdr 路径".to_string())?;
    let out = new_hidden_command(&bin)
        .args(["do", "agent.focus", "--terminal", &terminal_id])
        .output()
        .map_err(|e| format!("无法通知 Herdr 聚焦终端：{e}"))?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if msg.is_empty() {
            "Herdr 未能切换到目标终端，请确认 Herdr 已打开".into()
        } else {
            format!("切换 Herdr 终端失败：{msg}")
        });
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("/usr/bin/open").args(["-a", "Herdr"]).spawn();
    }
    dismiss_external_alert(app, alerts, id)
}

#[tauri::command]
fn get_integrations(
    app: tauri::AppHandle,
    cfg: State<'_, IntegrationState>,
) -> Result<IntegrationStatus, String> {
    let path = app_path(&app)?;
    let _ = integrations::ensure_notify_script(&path);
    let config = cfg.0.lock().map_err(error)?.clone();
    Ok(integrations::inspect_status(&path, &config))
}

#[tauri::command]
fn save_integration_config(
    app: tauri::AppHandle,
    cfg: State<'_, IntegrationState>,
    config: IntegrationConfig,
) -> Result<IntegrationStatus, String> {
    let path = app_path(&app)?;
    integrations::save_config(&path, &config)?;
    let stored = integrations::load_config(&path);
    *cfg.0.lock().map_err(error)? = stored.clone();
    Ok(integrations::inspect_status(&path, &stored))
}

#[tauri::command]
fn set_tool_integration(
    app: tauri::AppHandle,
    cfg: State<'_, IntegrationState>,
    tool: String,
    connect: bool,
) -> Result<IntegrationStatus, String> {
    let path = app_path(&app)?;
    let script = integrations::ensure_notify_script(&path)?;
    let config = cfg.0.lock().map_err(error)?.clone();
    let status = integrations::inspect_status(&path, &config);
    match tool.as_str() {
        "codex" => {
            let cfg_path = PathBuf::from(&status.codex_config_path);
            if connect {
                integrations::connect_codex(&cfg_path, &path, &script)?;
            } else {
                integrations::disconnect_codex(&cfg_path, &path)?;
            }
        }
        "gemini" => {
            let hooks_path = PathBuf::from(&status.gemini_hooks_path);
            if connect {
                integrations::connect_gemini(&hooks_path, &script)?;
            } else {
                integrations::disconnect_gemini(&hooks_path)?;
            }
        }
        // 2026-12-03：支持 Claude Code settings.json 一键接入与无损断开。
        "claude" => {
            let settings_path = PathBuf::from(&status.claude_settings_path);
            if connect {
                integrations::connect_claude(&settings_path, &script)?;
            } else {
                integrations::disconnect_claude(&settings_path)?;
            }
        }
        _ => return Err("不支持的工具类型".into()),
    }
    Ok(integrations::inspect_status(&path, &config))
}

#[tauri::command]
fn send_test_external_alert(app: tauri::AppHandle) -> Result<Vec<ExternalAlert>, String> {
    let alert = ExternalAlert {
        id: uuid::Uuid::new_v4().to_string(),
        source: "cli".into(),
        status: "done".into(),
        title: "外部任务提醒测试".into(),
        body: "以后 Claude Code、Herdr、Codex 或 Gemini 跑完任务就会这样跳出来提醒你".into(),
        context: "Lamby · 测试".into(),
        terminal_id: None,
        created_at: Local::now().to_rfc3339(),
    };
    push_and_notify(&app, alert, true)
}
// 2026-12-07：计算主窗口当前是否贴靠屏幕左/右边缘（用于边缘半隐 Peek 交互，唯一后端位置判断入口）。
fn detect_dock_edge(window: &tauri::WebviewWindow) -> Option<&'static str> {
    let pos = window.outer_position().ok()?;
    let size = window.inner_size().ok()?;
    let monitor = window
        .current_monitor()
        .ok()?
        .or_else(|| window.primary_monitor().ok()?)?;
    let area = monitor.work_area();
    let scale = monitor.scale_factor().max(1.0);
    let threshold = (28.0 * scale).round() as i32;
    let dist_left = pos.x - area.position.x;
    let dist_right = (area.position.x + area.size.width as i32) - (pos.x + size.width as i32);
    if dist_right <= threshold && dist_right <= dist_left {
        Some("right")
    } else if dist_left <= threshold {
        Some("left")
    } else {
        None
    }
}

fn emit_dock_edge(app: &tauri::AppHandle, window: &tauri::WebviewWindow) {
    let edge = detect_dock_edge(window);
    let _ = app.emit("dock-edge", edge);
}

#[tauri::command]
fn get_dock_edge(app: tauri::AppHandle) -> Option<String> {
    app.get_webview_window("main")
        .and_then(|w| detect_dock_edge(&w).map(str::to_string))
}

fn fit_window(window: &tauri::WebviewWindow, width: f64, height: f64) -> Result<(), String> {
    let old = window.outer_position().map_err(error)?;
    let old_size = window.inner_size().map_err(error)?;
    let monitor = window
        .current_monitor()
        .map_err(error)?
        .or(window.primary_monitor().map_err(error)?)
        .ok_or("未找到可用显示器")?;
    let area = monitor.work_area();
    let scale = monitor.scale_factor();
    let w = ((width * scale).round() as u32)
        .min(area.size.width.saturating_sub(4))
        .max(1);
    let h = ((height * scale).round() as u32)
        .min(area.size.height.saturating_sub(12))
        .max(1);
    let edge_pad = (2.0 * scale).round() as i32;
    let x = (old.x + old_size.width as i32 - w as i32).clamp(
        area.position.x + edge_pad,
        area.position.x + (area.size.width - w) as i32 - edge_pad,
    );
    let y = old.y.clamp(
        area.position.y + 6,
        area.position.y + (area.size.height - h) as i32 - 6,
    );
    if old_size.width != w || old_size.height != h {
        window.set_size(PhysicalSize::new(w, h)).map_err(error)?;
    }
    if old.x != x || old.y != y {
        window
            .set_position(PhysicalPosition::new(x, y))
            .map_err(error)?;
    }
    Ok(())
}
#[tauri::command]
fn set_layout(app: tauri::AppHandle, width: f64, height: f64) -> Result<(), String> {
    if !width.is_finite()
        || !height.is_finite()
        || !(60.0..=600.0).contains(&width)
        || !(40.0..=900.0).contains(&height)
    {
        return Err("窗口尺寸无效".into());
    }
    let w = app.get_webview_window("main").ok_or("窗口不可用")?;
    fit_window(&w, width, height)?;
    emit_dock_edge(&app, &w);
    // 2026-12-01：全屏休息遮罩激活期间不把主窗口重新浮起，待休息结束或退出后恢复显示。
    if !OVERLAY_ACTIVE.load(Ordering::SeqCst) {
        w.show().map_err(error)?;
    }
    Ok(())
}
fn show(app: &tauri::AppHandle) {
    if OVERLAY_ACTIVE.load(Ordering::SeqCst) {
        if let Some(overlay) = app.get_webview_window("break-overlay-0") {
            let _ = overlay.set_focus();
        }
        return;
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}
fn tray_action(app: &tauri::AppHandle, name: &str) {
    match name {
        "show" => show(app),
        "hide" => {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.hide();
            }
        }
        "settings" => {
            show(app);
            let _ = app.emit("open-settings", ());
        }
        "quit" => app.exit(0),
        "mode" | "skin" | "reminders" | "quick_focus" | "dnd" => {
            let state = app.state::<Backend>();
            let mut s = match state.0.lock() {
                Ok(s) => s,
                Err(_) => return,
            };
            let mut settings = s.settings.clone();
            let now = Local::now();
            let action = match name {
                "skin" => {
                    settings.skin = if settings.skin == "pixel" {
                        "bongo"
                    } else {
                        "pixel"
                    }
                    .into();
                    Action::SaveSettings { settings }
                }
                "mode" => {
                    settings.compact_mode = if settings.compact_mode == "pet" {
                        "capsule"
                    } else {
                        "pet"
                    }
                    .into();
                    Action::SaveSettings { settings }
                }
                // 2026-12-03：托盘支持一键快速专注与会议免打扰（1 小时 / 取消）。
                "quick_focus" => {
                    show(app);
                    Action::StartQuickFocus {
                        minutes: None,
                        title: None,
                    }
                }
                "dnd" => {
                    let next_mode = if s.is_dnd_active(now) { "off" } else { "1h" };
                    Action::SetDnd {
                        mode: next_mode.into(),
                    }
                }
                _ => {
                    let paused = s
                        .snapshot(now)
                        .map(|v| !v.hydration.paused)
                        .unwrap_or(false);
                    Action::PauseReminders { paused }
                }
            };
            match s
                .dispatch(action, now)
                .and_then(|_| s.snapshot(now))
            {
                Ok(v) => {
                    let _ = app.emit("snapshot", &v);
                }
                Err(e) => {
                    let _ = app.emit("backend-error", e);
                }
            }
        }
        _ => {}
    }
}
// 2026-12-07：全局快捷键统一处理入口（⌥⇧L 显隐展开面板 / ⌥⇧F 快速专注与暂停恢复 / ⌥⇧D 切换免打扰）。
fn handle_hotkey(app: &tauri::AppHandle, action: crate::hotkeys::HotkeyAction) {
    match action {
        crate::hotkeys::HotkeyAction::TogglePanel => {
            if OVERLAY_ACTIVE.load(Ordering::SeqCst) {
                return;
            }
            if let Some(w) = app.get_webview_window("main") {
                if !w.is_visible().unwrap_or(false) {
                    show(app);
                    let _ = app.emit("hotkey-action", "open-panel");
                } else {
                    let _ = w.set_focus();
                    let _ = app.emit("hotkey-action", "toggle-panel");
                }
            }
        }
        crate::hotkeys::HotkeyAction::ToggleQuickFocus => {
            let state = app.state::<Backend>();
            let now = Local::now();
            let mut s = match state.0.lock() {
                Ok(s) => s,
                Err(_) => return,
            };
            let op = match s.focus.as_ref().map(|f| f.phase.as_str()) {
                Some("running") => Action::PauseFocus,
                Some("paused") => Action::ResumeFocus,
                _ => {
                    show(app);
                    Action::StartQuickFocus {
                        minutes: None,
                        title: None,
                    }
                }
            };
            if let Ok(v) = s.dispatch(op, now).and_then(|_| s.snapshot(now)) {
                let _ = app.emit("snapshot", &v);
                let _ = app.emit("hotkey-action", "focus-toggled");
            }
        }
        crate::hotkeys::HotkeyAction::ToggleDnd => {
            let state = app.state::<Backend>();
            let now = Local::now();
            let mut s = match state.0.lock() {
                Ok(s) => s,
                Err(_) => return,
            };
            let next_mode = if s.is_manual_dnd_active(now) {
                "off"
            } else {
                "1h"
            };
            if let Ok(v) = s
                .dispatch(
                    Action::SetDnd {
                        mode: next_mode.into(),
                    },
                    now,
                )
                .and_then(|_| s.snapshot(now))
            {
                let _ = app.emit("snapshot", &v);
            }
        }
    }
}
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            speak,
            get_snapshot,
            dispatch,
            set_layout,
            get_dock_edge,
            keyboard_permission,
            export_backup,
            import_backup,
            get_external_alerts,
            dismiss_external_alert,
            dismiss_all_external_alerts,
            get_external_alert_history,
            clear_external_alert_history,
            get_agent_activity,
            get_autostart,
            set_autostart,
            focus_external_alert,
            get_integrations,
            save_integration_config,
            set_tool_integration,
            send_test_external_alert,
            preview_break_overlay,
            close_break_overlay
        ])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let path = app.path().app_data_dir()?;
            std::fs::create_dir_all(&path)?;
            let _ = integrations::ensure_notify_script(&path);
            let integration_cfg = integrations::load_config(&path);
            let store = Store::open(&path.join("lamby.sqlite3"), Local::now())
                .map_err(std::io::Error::other)?;
            let top = store.settings.always_on_top;
            let initial_lang = store.settings.language.clone();
            let initial_hotkeys = store.settings.global_shortcuts;
            crate::keyboard::set_enabled(store.settings.keyboard_reaction);
            crate::hotkeys::set_enabled(initial_hotkeys);
            app.manage(Backend(Mutex::new(store)));
            app.manage(ExternalAlerts(Mutex::new(VecDeque::new())));
            app.manage(ExternalAlertHistory(Mutex::new(VecDeque::new())));
            app.manage(AgentActivityState(Mutex::new(AgentActivityTracker::default())));
            app.manage(IntegrationState(Mutex::new(integration_cfg)));
            app.manage(DoneDeduperState(Mutex::new(integrations::DoneDeduper::default())));
            if let Some(w) = app.get_webview_window("main") {
                w.set_always_on_top(top)?;
                let saved = std::fs::read_to_string(path.join("window.json"))
                    .ok()
                    .and_then(|v| serde_json::from_str::<SavedWindow>(&v).ok());
                if let Some(p) = saved {
                    let size = w.inner_size()?;
                    w.set_position(PhysicalPosition::new(
                        p.x + p.width as i32 - size.width as i32,
                        p.y,
                    ))?;
                } else if let Some(m) = w.primary_monitor()? {
                    let a = m.work_area();
                    let size = w.inner_size()?;
                    w.set_position(PhysicalPosition::new(
                        a.position.x + a.size.width as i32 - size.width as i32 - 24,
                        a.position.y + 16,
                    ))?;
                }
                fit_window(&w, 176.0, 150.0).map_err(std::io::Error::other)?;
            }
            let menu = build_tray_menu(app.handle(), &initial_lang)?;
            #[cfg(target_os = "macos")]
            let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?;
            #[cfg(not(target_os = "macos"))]
            let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png"))?;
            TrayIconBuilder::with_id("lamby-tray")
                .icon(icon)
                .icon_as_template(cfg!(target_os = "macos"))
                .tooltip("羊小隅 · Lamby")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| tray_action(app, e.id.as_ref()))
                .on_tray_icon_event(|tray, e| {
                    if matches!(
                        e,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        show(tray.app_handle());
                    }
                })
                .build(app)?;
            let handle = app.handle().clone();
            crate::keyboard::start_if_allowed(&handle);
            // 2026-12-07：启动零权限原生全局快捷键监听。
            let hk_handle = app.handle().clone();
            crate::hotkeys::start(&handle, move |act| handle_hotkey(&hk_handle, act));
            // 2026-12-01：接收外部通知后按短窗口去重并推送到气泡与系统通知。
            // 2026-12-03：支持 --status working 仅点亮小羊绿呼吸指示点而不打扰弹窗，收到 done/blocked 自动清除对应 working 态。
            fn dispatch_incoming_alert(sock_handle: &tauri::AppHandle, alert: ExternalAlert) {
                let cli_key = format!(
                    "{}:{}",
                    alert.source,
                    alert.terminal_id.as_deref().unwrap_or("")
                );
                if alert.status == "working" {
                    let label = match alert.source.as_str() {
                        "claude" => "Claude",
                        "codex" => "Codex",
                        "gemini" => "Gemini",
                        "herdr" => "Herdr",
                        _ => "Agent",
                    }
                    .to_string();
                    update_cli_working(sock_handle, cli_key, Some(label));
                    return;
                }
                update_cli_working(sock_handle, cli_key, None);
                let suppress_os = if alert.status == "done" {
                    if let Some(ref tid) = alert.terminal_id {
                        sock_handle
                            .state::<DoneDeduperState>()
                            .0
                            .lock()
                            .map(|mut d| d.record_hook_done(tid, now_epoch_ms()))
                            .unwrap_or(false)
                    } else {
                        false
                    }
                } else {
                    false
                };
                let _ = push_and_notify(sock_handle, alert, !suppress_os);
            }
            // 2026-12-01：Unix Socket 接收外部工具与命令通知（仅当前用户权限）。
            #[cfg(unix)]
            {
                let sock_handle = app.handle().clone();
                let sock_file = integrations::socket_path(&path);
                std::thread::spawn(move || {
                    use std::os::unix::fs::PermissionsExt;
                    use std::os::unix::net::UnixListener;
                    if sock_file.exists() {
                        let _ = std::fs::remove_file(&sock_file);
                    }
                    let Ok(listener) = UnixListener::bind(&sock_file) else {
                        return;
                    };
                    let _ = std::fs::set_permissions(&sock_file, std::fs::Permissions::from_mode(0o600));
                    for stream in listener.incoming() {
                        let Ok(stream) = stream else { continue };
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
                        let mut reader = BufReader::new(stream.take(8193));
                        let mut line = String::new();
                        if reader.read_line(&mut line).is_ok() && !line.trim().is_empty() {
                            let enabled = sock_handle
                                .state::<IntegrationState>()
                                .0
                                .lock()
                                .map(|c| c.enabled)
                                .unwrap_or(true);
                            if enabled {
                                if let Ok(alert) = integrations::build_alert_from_line(line.trim()) {
                                    dispatch_incoming_alert(&sock_handle, alert);
                                }
                            }
                        }
                    }
                });
            }
            // 2026-12-01：Windows 本地回环 TCP 接收外部工具通知，写入随机端口与令牌供 lamby-notify 调用。
            #[cfg(windows)]
            {
                let tcp_handle = app.handle().clone();
                let ep_path = integrations::endpoint_file_path(&path);
                std::thread::spawn(move || {
                    let Ok(listener) = std::net::TcpListener::bind("127.0.0.1:0") else {
                        return;
                    };
                    let Ok(addr) = listener.local_addr() else {
                        return;
                    };
                    let token = uuid::Uuid::new_v4().to_string();
                    let ep_json = serde_json::json!({
                        "port": addr.port(),
                        "token": token,
                    });
                    if let Ok(text) = serde_json::to_string_pretty(&ep_json) {
                        let _ = std::fs::write(&ep_path, format!("{text}\n"));
                    }
                    for stream in listener.incoming() {
                        let Ok(stream) = stream else { continue };
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
                        let mut reader = BufReader::new(stream.take(8193));
                        let mut line = String::new();
                        if reader.read_line(&mut line).is_ok() && !line.trim().is_empty() {
                            let enabled = tcp_handle
                                .state::<IntegrationState>()
                                .0
                                .lock()
                                .map(|c| c.enabled)
                                .unwrap_or(true);
                            if enabled {
                                if let Ok(alert) =
                                    integrations::build_alert_from_tcp_line(line.trim(), &token)
                                {
                                    dispatch_incoming_alert(&tcp_handle, alert);
                                }
                            }
                        }
                    }
                });
            }
            // 2026-12-01：仅当 Herdr 运行中（herdr-app.sock 存在）时轻轮询 Agent 状态，不误启动 Herdr。
            {
                let herdr_handle = app.handle().clone();
                std::thread::spawn(move || {
                    let mut prev_states: HashMap<String, String> = HashMap::new();
                    let mut initialized = false;
                    loop {
                        std::thread::sleep(Duration::from_secs(2));
                        let cfg = herdr_handle
                            .state::<IntegrationState>()
                            .0
                            .lock()
                            .map(|c| c.clone())
                            .unwrap_or_default();
                        if !cfg.enabled || !cfg.herdr_watch {
                            prev_states.clear();
                            initialized = false;
                            reconcile_herdr_queue(&herdr_handle, &[], true);
                            update_herdr_activity(&herdr_handle, AgentActivity::default());
                            continue;
                        }
                        let home = integrations::user_home_dir();
                        let herdr_app_home = std::env::var("HERDR_APP_HOME").ok();
                        let sock_exists = integrations::herdr_socket_path(
                            home.as_deref(),
                            herdr_app_home.as_deref(),
                        )
                        .is_some_and(|p| p.exists());
                        if !sock_exists {
                            prev_states.clear();
                            initialized = false;
                            reconcile_herdr_queue(&herdr_handle, &[], true);
                            update_herdr_activity(&herdr_handle, AgentActivity::default());
                            continue;
                        }
                        let path_env = std::env::var("PATH").ok();
                        let Some(bin) = integrations::detect_herdr_bin(
                            &cfg.custom_herdr_bin,
                            home.as_deref(),
                            path_env.as_deref(),
                        ) else {
                            continue;
                        };
                        let Ok(out) = new_hidden_command(&bin).arg("ls").output() else {
                            continue;
                        };
                        if !out.status.success() {
                            continue;
                        }
                        let Ok(text) = String::from_utf8(out.stdout) else {
                            continue;
                        };
                        let Ok(current) = integrations::parse_herdr_ls(&text) else {
                            continue;
                        };
                        update_herdr_activity(
                            &herdr_handle,
                            integrations::summarize_herdr_working(&current),
                        );
                        let new_alerts = integrations::diff_herdr_states(
                            &mut prev_states,
                            &mut initialized,
                            &current,
                            &Local::now().to_rfc3339(),
                        );
                        // 2026-12-01：先按实时终端状态自动收起已处理的 blocked 提醒；对留下的新跃迁用 hc 富化详情并去重。
                        let reconciled = reconcile_herdr_queue(&herdr_handle, &current, false);
                        let hc_bin = integrations::detect_hc_bin(
                            Some(&bin),
                            home.as_deref(),
                            path_env.as_deref(),
                        );
                        let mut pushed_any = false;
                        for mut alert in new_alerts {
                            if alert.status == "done" {
                                if let Some(ref tid) = alert.terminal_id {
                                    let should_emit = herdr_handle
                                        .state::<DoneDeduperState>()
                                        .0
                                        .lock()
                                        .map(|mut d| d.should_emit_herdr_done(tid, now_epoch_ms()))
                                        .unwrap_or(true);
                                    if !should_emit {
                                        continue;
                                    }
                                }
                            }
                            if let (Some(ref hc), Some(tid)) = (&hc_bin, alert.terminal_id.as_deref()) {
                                if let Some(state) = current.iter().find(|s| s.terminal == tid) {
                                    let (hc_title, hc_cwd) = new_hidden_command(hc)
                                        .args(["get", tid, "--json"])
                                        .output()
                                        .ok()
                                        .filter(|o| o.status.success())
                                        .and_then(|o| String::from_utf8(o.stdout).ok())
                                        .map(|raw| integrations::parse_hc_get_meta(&raw))
                                        .unwrap_or_default();
                                    let snippet = if alert.status == "blocked" || hc_title.is_empty() {
                                        new_hidden_command(hc)
                                            .args(["read", tid])
                                            .output()
                                            .ok()
                                            .filter(|o| o.status.success())
                                            .and_then(|o| String::from_utf8(o.stdout).ok())
                                            .map(|raw| integrations::extract_terminal_snippet(&raw, &alert.status))
                                            .unwrap_or_default()
                                    } else {
                                        String::new()
                                    };
                                    integrations::apply_herdr_enrichment(
                                        &mut alert,
                                        state,
                                        &hc_title,
                                        hc_cwd.as_deref(),
                                        &snippet,
                                        home.as_deref(),
                                    );
                                }
                            }
                            if push_and_notify(&herdr_handle, alert, true).is_ok() {
                                pushed_any = true;
                            }
                        }
                        if !pushed_any {
                            if let Some(list) = reconciled {
                                let _ = herdr_handle.emit("external-alerts", &list);
                            }
                        }
                    }
                });
            }
            std::thread::spawn(move || {
                let mut ticks = 0u64;
                let mut last_reminder = String::new();
                loop {
                    std::thread::sleep(Duration::from_secs(1));
                    ticks += 1;
                    // 2026-12-07：每 2 秒执行一次零权限系统传感采样（空闲秒数、锁屏、防息屏与麦克风/演示态）。
                    let probe = if ticks % 2 == 0 {
                        Some(crate::presence::sample_system_probe())
                    } else {
                        None
                    };
                    let state = handle.state::<Backend>();
                    let result = state.0.lock().map_err(error).and_then(|mut s| {
                        let now = Local::now();
                        let presence_events = if let Some(ref p) = probe {
                            s.apply_presence(p, now)?
                        } else {
                            crate::presence::PresenceEvents::default()
                        };
                        let events = s.tick(now)?;
                        let v = s.snapshot(now)?;
                        let reminder_id = v
                            .reminder
                            .as_ref()
                            .map(|r| r.id.clone())
                            .unwrap_or_default();
                        let reminder_changed = reminder_id != last_reminder;
                        if v.settings.notifications_enabled && !v.dnd_active && reminder_changed {
                            if let Some(r) = &v.reminder {
                                if s.claim_reminder_notification(&r.id, now)? {
                                    let _ = handle
                                        .notification()
                                        .builder()
                                        .title("羊小隅")
                                        .body(&r.title)
                                        .show();
                                }
                            }
                        }
                        last_reminder = reminder_id;
                        if v.settings.notifications_enabled && !v.dnd_active {
                            if events.water_due {
                                let _ = handle
                                    .notification()
                                    .builder()
                                    .title("羊小隅")
                                    .body("喝口水吧，小羊在等你。")
                                    .show();
                            }
                            if events.focus_finished {
                                let _ = handle
                                    .notification()
                                    .builder()
                                    .title("这段计时完成啦")
                                    .body("回到小羊身边，安排下一步。")
                                    .show();
                            }
                        }
                        if v.focus.is_some()
                            || v.focus_end_prompt.is_some()
                            || events.water_due
                            || events.focus_finished
                            || events.open_break_overlay
                            || events.lock_screen
                            || events.break_finished
                            || presence_events.state_changed
                            || presence_events.returned_from_away_secs.is_some()
                            || presence_events.should_pause_focus
                            || reminder_changed
                            || ticks % 15 == 0
                        {
                            handle.emit("snapshot", &v).map_err(error)?;
                        }
                        Ok((
                            events.lock_screen,
                            events.open_break_overlay,
                            events.break_finished,
                        ))
                    });
                    match result {
                        Ok((do_lock, do_overlay, break_done)) => {
                            if do_lock {
                                if let Err(e) = lock_screen_now() {
                                    let _ = handle.emit("backend-error", e);
                                }
                            } else if do_overlay {
                                if let Err(e) = open_break_overlays(&handle, false) {
                                    let _ = handle.emit("backend-error", e);
                                }
                            } else if break_done {
                                close_break_overlays(&handle);
                            }
                        }
                        Err(e) => {
                            let _ = handle.emit("backend-error", e);
                        }
                    }
                    if ticks % 15 == 0 {
                        if let Some(w) = handle.get_webview_window("main") {
                            if let (Ok(size), Ok(scale)) = (w.inner_size(), w.scale_factor()) {
                                let _ = fit_window(
                                    &w,
                                    size.width as f64 / scale,
                                    size.height as f64 / scale,
                                );
                            }
                        }
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                if window.label() == "main" {
                    let _ = window.hide();
                }
            }
            WindowEvent::Moved(position) => {
                if window.label() == "main" {
                    if let Some(w) = window.app_handle().get_webview_window("main") {
                        emit_dock_edge(window.app_handle(), &w);
                    }
                    if let (Ok(path), Ok(size)) =
                        (app_path(window.app_handle()), window.inner_size())
                    {
                        let saved = SavedWindow {
                            x: position.x,
                            y: position.y,
                            width: size.width,
                        };
                        if let Ok(text) = serde_json::to_string(&saved) {
                            let _ = std::fs::write(path.join("window.json"), text);
                        }
                    }
                }
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("羊小隅启动失败，请检查本机应用数据目录是否可写");
}
