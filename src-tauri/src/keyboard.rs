// 2026-11-30：只监听“发生敲击”的事件，绝不读取按键字符或记录输入内容。
use std::sync::atomic::{AtomicBool, Ordering};
static ENABLED: AtomicBool = AtomicBool::new(false);
pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}
#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use std::ffi::c_void;
    use tauri::Emitter;
    static STARTED: AtomicBool = AtomicBool::new(false);
    type Ptr = *mut c_void;
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGPreflightListenEventAccess() -> bool;
        fn CGRequestListenEventAccess() -> bool;
        fn CGEventTapCreate(
            tap: u32,
            place: u32,
            options: u32,
            mask: u64,
            callback: unsafe extern "C" fn(Ptr, u32, Ptr, Ptr) -> Ptr,
            user: Ptr,
        ) -> Ptr;
        fn CGEventTapEnable(tap: Ptr, enable: bool);
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFMachPortCreateRunLoopSource(allocator: Ptr, port: Ptr, order: isize) -> Ptr;
        fn CFRunLoopGetCurrent() -> Ptr;
        fn CFRunLoopAddSource(runloop: Ptr, source: Ptr, mode: Ptr);
        fn CFRunLoopRun();
        static kCFRunLoopCommonModes: Ptr;
    }
    struct Context {
        app: tauri::AppHandle,
        tap: Ptr,
        last: std::time::Instant,
    }
    unsafe extern "C" fn callback(_proxy: Ptr, event_type: u32, event: Ptr, user: Ptr) -> Ptr {
        let ctx = &mut *(user as *mut Context);
        if event_type == 0xFFFF_FFFE || event_type == 0xFFFF_FFFF {
            CGEventTapEnable(ctx.tap, true);
            return event;
        }
        if event_type == 10
            && ENABLED.load(Ordering::Relaxed)
            && ctx.last.elapsed().as_millis() >= 35
        {
            ctx.last = std::time::Instant::now();
            let _ = ctx.app.emit("typing-pulse", ());
        }
        event
    }
    pub fn allowed() -> bool {
        unsafe { CGPreflightListenEventAccess() }
    }
    pub fn request() -> bool {
        unsafe { CGRequestListenEventAccess() }
    }
    pub fn start(app: &tauri::AppHandle) {
        if !allowed() || STARTED.swap(true, Ordering::SeqCst) {
            return;
        }
        let handle = app.clone();
        std::thread::spawn(move || unsafe {
            let context = Box::into_raw(Box::new(Context {
                app: handle,
                tap: std::ptr::null_mut(),
                last: std::time::Instant::now(),
            }));
            let tap = CGEventTapCreate(1, 0, 1, 1 << 10, callback, context as Ptr);
            if tap.is_null() {
                let ctx = Box::from_raw(context);
                let _ = ctx.app.emit(
                    "backend-error",
                    "输入监控已允许，但键盘监听未能启动。请退出并重新打开羊小隅后重试。",
                );
                drop(ctx);
                STARTED.store(false, Ordering::SeqCst);
                return;
            }
            (*context).tap = tap;
            let source = CFMachPortCreateRunLoopSource(std::ptr::null_mut(), tap, 0);
            CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopCommonModes);
            CGEventTapEnable(tap, true);
            CFRunLoopRun();
        });
    }
}
#[cfg(target_os = "windows")]
mod win {
    use super::*;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
    use std::sync::mpsc::{sync_channel, SyncSender};
    use std::sync::OnceLock;
    use std::time::Instant;
    use tauri::Emitter;

    static STARTED: AtomicBool = AtomicBool::new(false);
    static LAST_PULSE_MS: AtomicU64 = AtomicU64::new(0);
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    static PULSE_TX: OnceLock<SyncSender<()>> = OnceLock::new();

    const WH_KEYBOARD_LL: i32 = 13;
    const WM_KEYDOWN: usize = 0x0100;
    const WM_SYSKEYDOWN: usize = 0x0104;

    #[repr(C)]
    struct Msg {
        hwnd: *mut c_void,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt_x: i32,
        pt_y: i32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetWindowsHookExW(
            id_hook: i32,
            lpfn: unsafe extern "system" fn(i32, usize, isize) -> isize,
            hmod: *mut c_void,
            dw_thread_id: u32,
        ) -> *mut c_void;
        fn CallNextHookEx(hhk: *mut c_void, n_code: i32, w_param: usize, l_param: isize)
            -> isize;
        fn GetMessageW(
            lp_msg: *mut Msg,
            hwnd: *mut c_void,
            w_msg_filter_min: u32,
            w_msg_filter_max: u32,
        ) -> i32;
    }

    // 2026-12-01：Windows 低级键盘钩子仅感知按键按下并做 35ms 节流，不读取键码或输入内容。
    unsafe extern "system" fn hook_proc(n_code: i32, w_param: usize, l_param: isize) -> isize {
        if n_code >= 0
            && (w_param == WM_KEYDOWN || w_param == WM_SYSKEYDOWN)
            && ENABLED.load(Ordering::Relaxed)
        {
            let now_ms = ORIGIN.get_or_init(Instant::now).elapsed().as_millis() as u64;
            let prev = LAST_PULSE_MS.load(AtomicOrdering::Relaxed);
            if now_ms.saturating_sub(prev) >= 35 {
                LAST_PULSE_MS.store(now_ms, AtomicOrdering::Relaxed);
                if let Some(tx) = PULSE_TX.get() {
                    let _ = tx.try_send(());
                }
            }
        }
        CallNextHookEx(std::ptr::null_mut(), n_code, w_param, l_param)
    }

    pub fn start(app: &tauri::AppHandle) {
        if STARTED.swap(true, Ordering::SeqCst) {
            return;
        }
        let _ = ORIGIN.set(Instant::now());
        let (tx, rx) = sync_channel::<()>(1);
        let _ = PULSE_TX.set(tx);
        let emit_handle = app.clone();
        std::thread::spawn(move || {
            while rx.recv().is_ok() {
                let _ = emit_handle.emit("typing-pulse", ());
            }
        });
        std::thread::spawn(move || unsafe {
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, hook_proc, std::ptr::null_mut(), 0);
            if hook.is_null() {
                STARTED.store(false, Ordering::SeqCst);
                return;
            }
            let mut msg = std::mem::zeroed::<Msg>();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
        });
    }
}
pub fn permission(app: &tauri::AppHandle, request: bool) -> bool {
    #[cfg(target_os = "macos")]
    {
        let allowed = if request {
            mac::request()
        } else {
            mac::allowed()
        };
        if allowed {
            mac::start(app);
        }
        allowed
    }
    #[cfg(target_os = "windows")]
    {
        let _ = request;
        if ENABLED.load(Ordering::Relaxed) {
            win::start(app);
        }
        true
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (app, request);
        false
    }
}
pub fn start_if_allowed(app: &tauri::AppHandle) {
    // 2026-11-30：跨应用开关关闭时不安装系统监听；本地响应由前端独立处理。
    if !ENABLED.load(Ordering::Relaxed) {
        return;
    }
    #[cfg(target_os = "macos")]
    mac::start(app);
    #[cfg(target_os = "windows")]
    win::start(app);
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = app;
}
