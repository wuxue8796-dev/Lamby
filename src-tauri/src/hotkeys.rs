// 2026-12-07：零权限全局快捷键单一入口（macOS Carbon RegisterEventHotKey / Windows RegisterHotKey），无需辅助功能或输入监控权限。
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyAction {
    TogglePanel,
    ToggleQuickFocus,
    ToggleDnd,
}

static ENABLED: AtomicBool = AtomicBool::new(true);

pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn is_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

#[cfg(all(feature = "desktop", target_os = "macos"))]
pub fn start<F>(app: &tauri::AppHandle, on_action: F)
where
    F: Fn(HotkeyAction) + Send + Sync + 'static,
{
    use std::ffi::c_void;
    use std::sync::OnceLock;

    static HANDLER: OnceLock<Box<dyn Fn(HotkeyAction) + Send + Sync>> = OnceLock::new();
    if HANDLER.set(Box::new(on_action)).is_err() {
        return;
    }

    #[repr(C)]
    struct EventTypeSpec {
        event_class: u32,
        event_kind: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct EventHotKeyID {
        signature: u32,
        id: u32,
    }

    type Ptr = *mut c_void;
    type EventHandlerUPP = unsafe extern "C" fn(Ptr, Ptr, Ptr) -> i32;

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn GetApplicationEventTarget() -> Ptr;
        fn InstallEventHandler(
            in_target: Ptr,
            in_handler: EventHandlerUPP,
            in_num_types: u32,
            in_list: *const EventTypeSpec,
            in_user_data: Ptr,
            out_ref: *mut Ptr,
        ) -> i32;
        fn RegisterEventHotKey(
            in_hot_key_code: u32,
            in_hot_key_modifiers: u32,
            in_hot_key_id: EventHotKeyID,
            in_target: Ptr,
            in_options: u32,
            out_ref: *mut Ptr,
        ) -> i32;
        fn GetEventParameter(
            in_event: Ptr,
            in_name: u32,
            in_desired_type: u32,
            out_actual_type: *mut u32,
            in_buffer_size: usize,
            out_actual_size: *mut usize,
            out_data: Ptr,
        ) -> i32;
    }

    const K_EVENT_CLASS_KEYBOARD: u32 = 0x6b65_7962; // 'keyb'
    const K_EVENT_HOT_KEY_PRESSED: u32 = 5;
    const K_EVENT_PARAM_DIRECT_OBJECT: u32 = 0x2d2d_2d2d; // '----'
    const TYPE_EVENT_HOT_KEY_ID: u32 = 0x686b_6964; // 'hkid'
    const SIGNATURE: u32 = 0x4c4d_4259; // 'LMBY'
    const OPTION_SHIFT_MASK: u32 = 0x0800 | 0x0200; // optionKey | shiftKey
    const K_VK_ANSI_L: u32 = 0x25;
    const K_VK_ANSI_F: u32 = 0x03;
    const K_VK_ANSI_D: u32 = 0x02;

    unsafe extern "C" fn callback(_next: Ptr, event: Ptr, _user_data: Ptr) -> i32 {
        if !ENABLED.load(Ordering::Relaxed) {
            return 0;
        }
        let mut hk_id = EventHotKeyID {
            signature: 0,
            id: 0,
        };
        let status = GetEventParameter(
            event,
            K_EVENT_PARAM_DIRECT_OBJECT,
            TYPE_EVENT_HOT_KEY_ID,
            std::ptr::null_mut(),
            std::mem::size_of::<EventHotKeyID>(),
            std::ptr::null_mut(),
            &mut hk_id as *mut EventHotKeyID as Ptr,
        );
        if status == 0 && hk_id.signature == SIGNATURE {
            let action = match hk_id.id {
                1 => Some(HotkeyAction::TogglePanel),
                2 => Some(HotkeyAction::ToggleQuickFocus),
                3 => Some(HotkeyAction::ToggleDnd),
                _ => None,
            };
            if let (Some(act), Some(cb)) = (action, HANDLER.get()) {
                cb(act);
            }
        }
        0
    }

    // 2026-12-07：Carbon HIToolbox 全局热键必须在主线程注册。
    let _ = app.run_on_main_thread(move || unsafe {
        let target = GetApplicationEventTarget();
        if target.is_null() {
            return;
        }
        let spec = EventTypeSpec {
            event_class: K_EVENT_CLASS_KEYBOARD,
            event_kind: K_EVENT_HOT_KEY_PRESSED,
        };
        let mut handler_ref: Ptr = std::ptr::null_mut();
        if InstallEventHandler(
            target,
            callback,
            1,
            &spec,
            std::ptr::null_mut(),
            &mut handler_ref,
        ) != 0
        {
            return;
        }
        for (id, keycode) in [(1, K_VK_ANSI_L), (2, K_VK_ANSI_F), (3, K_VK_ANSI_D)] {
            let mut hk_ref: Ptr = std::ptr::null_mut();
            let _ = RegisterEventHotKey(
                keycode,
                OPTION_SHIFT_MASK,
                EventHotKeyID {
                    signature: SIGNATURE,
                    id,
                },
                target,
                0,
                &mut hk_ref,
            );
        }
    });
}

#[cfg(all(feature = "desktop", target_os = "windows"))]
pub fn start<F>(_app: &tauri::AppHandle, on_action: F)
where
    F: Fn(HotkeyAction) + Send + Sync + 'static,
{
    use std::ffi::c_void;
    use std::sync::atomic::AtomicBool;

    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }

    #[repr(C)]
    struct POINT {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct MSG {
        hwnd: *mut c_void,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt: POINT,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterHotKey(hwnd: *mut c_void, id: i32, modifiers: u32, vk: u32) -> i32;
        fn GetMessageW(msg: *mut MSG, hwnd: *mut c_void, min: u32, max: u32) -> i32;
    }

    const MOD_ALT: u32 = 0x0001;
    const MOD_SHIFT: u32 = 0x0004;
    const MOD_NOREPEAT: u32 = 0x4000;
    const WM_HOTKEY: u32 = 0x0312;
    const VK_L: u32 = 0x4C;
    const VK_F: u32 = 0x46;
    const VK_D: u32 = 0x44;

    std::thread::spawn(move || unsafe {
        let mods = MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
        let _ = RegisterHotKey(std::ptr::null_mut(), 1, mods, VK_L);
        let _ = RegisterHotKey(std::ptr::null_mut(), 2, mods, VK_F);
        let _ = RegisterHotKey(std::ptr::null_mut(), 3, mods, VK_D);
        let mut msg = MSG {
            hwnd: std::ptr::null_mut(),
            message: 0,
            w_param: 0,
            l_param: 0,
            time: 0,
            pt: POINT { x: 0, y: 0 },
        };
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_HOTKEY && ENABLED.load(Ordering::Relaxed) {
                match msg.w_param {
                    1 => on_action(HotkeyAction::TogglePanel),
                    2 => on_action(HotkeyAction::ToggleQuickFocus),
                    3 => on_action(HotkeyAction::ToggleDnd),
                    _ => {}
                }
            }
        }
    });
}

#[cfg(not(all(
    feature = "desktop",
    any(target_os = "macos", target_os = "windows")
)))]
pub fn start<F>(_app: &tauri::AppHandle, _on_action: F)
where
    F: Fn(HotkeyAction) + Send + Sync + 'static,
{
}
