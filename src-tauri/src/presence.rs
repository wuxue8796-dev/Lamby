// 2026-12-07：系统无感传感单一入口——零权限离开工位检测、自动会议/演示免打扰与纯状态机演进。
use chrono::{DateTime, Local};

/// 单次系统无感采样快照（纯数据，便于跨平台与单元测试注入）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SystemProbe {
    /// 距离上次系统任意键鼠/触控板操作的秒数。
    pub idle_seconds: u64,
    /// 系统是否已锁屏。
    pub screen_locked: bool,
    /// 是否有应用持有「禁止屏幕休眠」断言（如看视频、投屏、会议中），避免误判为离开工位。
    pub display_sleep_prevented: bool,
    /// 自动免打扰命中原因："mic"（麦克风通话/会议中）或 "presentation"（全屏演示/独占）。
    pub meeting_reason: Option<String>,
}

/// 传感状态机配置（来自 Store::settings）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresenceConfig {
    pub auto_meeting_dnd: bool,
    pub idle_reset_enabled: bool,
    pub away_threshold_secs: u64,
    pub sleepy_threshold_secs: u64,
    pub pause_focus_on_away: bool,
}

impl Default for PresenceConfig {
    fn default() -> Self {
        Self {
            auto_meeting_dnd: true,
            idle_reset_enabled: true,
            away_threshold_secs: 300,
            sleepy_threshold_secs: 180,
            pause_focus_on_away: false,
        }
    }
}

/// 单次推进后向业务层发出的无感事件。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PresenceEvents {
    /// 刚从有效离开（达到阈值）回到工位，携带实际离开秒数，供顺延喝水与久坐提醒。
    pub returned_from_away_secs: Option<u64>,
    /// 刚进入离开态且用户开启了「离开自动暂停专注」。
    pub should_pause_focus: bool,
    /// 对外可见状态（auto_dnd / away / system_sleepy）是否发生变化。
    pub state_changed: bool,
}

/// 暴露给 Store 与 Snapshot 的瞬态传感摘要。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PresenceState {
    pub auto_dnd_reason: Option<String>,
    pub away_active: bool,
    pub system_sleepy: bool,
}

/// 离开工位与自动免打扰统一状态机（Active ↔ Away，回归瞬间结算）。
#[derive(Clone, Debug, Default)]
pub struct PresenceTracker {
    away_since: Option<DateTime<Local>>,
    paused_focus_for_current_away: bool,
    last_state: PresenceState,
}

impl PresenceTracker {
    pub fn state(&self) -> PresenceState {
        self.last_state.clone()
    }

    // 2026-12-07：纯函数状态推进；离开判定会自动避开「禁止息屏」场景（如看视频/演示）。
    pub fn update(
        &mut self,
        probe: &SystemProbe,
        cfg: &PresenceConfig,
        now: DateTime<Local>,
    ) -> PresenceEvents {
        let mut events = PresenceEvents::default();
        let away_threshold = cfg.away_threshold_secs.max(60);
        let sleepy_threshold = cfg.sleepy_threshold_secs.max(30);

        let is_away_now = probe.screen_locked
            || (!probe.display_sleep_prevented && probe.idle_seconds >= away_threshold);

        if is_away_now {
            if self.away_since.is_none() {
                // 反推离开起始时刻：如果是因为闲置达到阈值进入，回溯已闲置秒数。
                let backdate = if probe.screen_locked {
                    0
                } else {
                    probe.idle_seconds.min(away_threshold) as i64
                };
                self.away_since = Some(now - chrono::Duration::seconds(backdate));
                self.paused_focus_for_current_away = false;
            }
            if cfg.pause_focus_on_away && !self.paused_focus_for_current_away {
                self.paused_focus_for_current_away = true;
                events.should_pause_focus = true;
            }
        } else if let Some(since) = self.away_since {
            // 仅在真正有用户交互（idle_seconds < 5）或锁屏解除且非持续空闲时结算回归。
            let actively_returned = !probe.screen_locked && probe.idle_seconds < 5;
            if actively_returned {
                let away_secs = (now - since).num_seconds().max(0) as u64;
                self.away_since = None;
                self.paused_focus_for_current_away = false;
                if cfg.idle_reset_enabled && away_secs >= away_threshold {
                    events.returned_from_away_secs = Some(away_secs);
                }
            }
        }

        let auto_dnd_reason = if cfg.auto_meeting_dnd {
            probe.meeting_reason.clone()
        } else {
            None
        };
        let away_active = self.away_since.is_some();
        let system_sleepy = !away_active
            && !probe.screen_locked
            && !probe.display_sleep_prevented
            && probe.idle_seconds >= sleepy_threshold;

        let next_state = PresenceState {
            auto_dnd_reason,
            away_active,
            system_sleepy,
        };
        if next_state != self.last_state {
            self.last_state = next_state;
            events.state_changed = true;
        }
        events
    }
}

/// 采样当前操作系统的无感状态（仅桌面端执行原生 FFI，零隐私权限请求）。
pub fn sample_system_probe() -> SystemProbe {
    #[cfg(all(feature = "desktop", target_os = "macos"))]
    {
        mac::sample()
    }
    #[cfg(all(feature = "desktop", target_os = "windows"))]
    {
        win::sample()
    }
    #[cfg(not(all(
        feature = "desktop",
        any(target_os = "macos", target_os = "windows")
    )))]
    {
        SystemProbe::default()
    }
}

#[cfg(all(feature = "desktop", target_os = "macos"))]
mod mac {
    use super::SystemProbe;
    use std::ffi::{c_char, c_void, CStr};

    type Ptr = *const c_void;

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state_id: i32, event_type: u32) -> f64;
        fn CGSessionCopyCurrentDictionary() -> Ptr;
        fn CGMainDisplayID() -> u32;
        fn CGDisplayIsCaptured(display: u32) -> i32;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringCreateWithCString(alloc: Ptr, c_str: *const c_char, encoding: u32) -> Ptr;
        fn CFDictionaryGetValue(dict: Ptr, key: Ptr) -> Ptr;
        fn CFGetTypeID(cf: Ptr) -> usize;
        fn CFBooleanGetTypeID() -> usize;
        fn CFBooleanGetValue(boolean: Ptr) -> u8;
        fn CFNumberGetTypeID() -> usize;
        fn CFNumberGetValue(number: Ptr, the_type: isize, value_ptr: *mut c_void) -> u8;
        fn CFRelease(cf: Ptr);
    }

    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOPMCopyAssertionsStatus(assertions_status: *mut Ptr) -> i32;
    }

    #[repr(C)]
    struct AudioObjectPropertyAddress {
        selector: u32,
        scope: u32,
        element: u32,
    }

    #[link(name = "CoreAudio", kind = "framework")]
    unsafe extern "C" {
        fn AudioObjectGetPropertyDataSize(
            object_id: u32,
            address: *const AudioObjectPropertyAddress,
            qualifier_data_size: u32,
            qualifier_data: Ptr,
            out_data_size: *mut u32,
        ) -> i32;
        fn AudioObjectGetPropertyData(
            object_id: u32,
            address: *const AudioObjectPropertyAddress,
            qualifier_data_size: u32,
            qualifier_data: Ptr,
            io_data_size: *mut u32,
            out_data: *mut c_void,
        ) -> i32;
    }

    const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
    const K_CF_NUMBER_SINT32_TYPE: isize = 3;

    fn idle_seconds() -> u64 {
        let secs = unsafe { CGEventSourceSecondsSinceLastEventType(0, u32::MAX) };
        if secs.is_finite() && secs > 0.0 {
            secs as u64
        } else {
            0
        }
    }

    fn is_screen_locked() -> bool {
        unsafe {
            let dict = CGSessionCopyCurrentDictionary();
            if dict.is_null() {
                return false;
            }
            let key_c = CStr::from_bytes_with_nul(b"CGSSessionScreenIsLocked\0").unwrap();
            let key = CFStringCreateWithCString(
                std::ptr::null(),
                key_c.as_ptr(),
                K_CF_STRING_ENCODING_UTF8,
            );
            let mut locked = false;
            if !key.is_null() {
                let val = CFDictionaryGetValue(dict, key);
                if !val.is_null() && CFGetTypeID(val) == CFBooleanGetTypeID() {
                    locked = CFBooleanGetValue(val) != 0;
                }
                CFRelease(key);
            }
            CFRelease(dict);
            locked
        }
    }

    fn is_display_sleep_prevented() -> bool {
        unsafe {
            let mut dict: Ptr = std::ptr::null();
            if IOPMCopyAssertionsStatus(&mut dict) != 0 || dict.is_null() {
                return false;
            }
            let mut prevented = false;
            for raw_key in [
                b"PreventUserIdleDisplaySleep\0".as_slice(),
                b"NoDisplaySleepAssertion\0".as_slice(),
            ] {
                let key_c = CStr::from_bytes_with_nul(raw_key).unwrap();
                let key = CFStringCreateWithCString(
                    std::ptr::null(),
                    key_c.as_ptr(),
                    K_CF_STRING_ENCODING_UTF8,
                );
                if !key.is_null() {
                    let val = CFDictionaryGetValue(dict, key);
                    if !val.is_null() && CFGetTypeID(val) == CFNumberGetTypeID() {
                        let mut count: i32 = 0;
                        if CFNumberGetValue(
                            val,
                            K_CF_NUMBER_SINT32_TYPE,
                            &mut count as *mut i32 as *mut c_void,
                        ) != 0
                            && count > 0
                        {
                            prevented = true;
                        }
                    }
                    CFRelease(key);
                }
                if prevented {
                    break;
                }
            }
            CFRelease(dict);
            prevented
        }
    }

    // 2026-12-07：通过 CoreAudio 只读硬件状态查询是否有音频输入设备（麦克风）正被使用，零录音权限、不触发橙点。
    fn is_microphone_active() -> bool {
        const SYSTEM_OBJECT: u32 = 1;
        const PROP_DEVICES: u32 = 0x6465_7623; // 'dev#'
        const SCOPE_GLOBAL: u32 = 0x676c_6f62; // 'glob'
        const SCOPE_INPUT: u32 = 0x696e_7074; // 'inpt'
        const PROP_STREAM_CONFIG: u32 = 0x736c_6179; // 'slay'
        const PROP_RUNNING_SOMEWHERE: u32 = 0x676f_6e65; // 'gone'

        unsafe {
            let devices_addr = AudioObjectPropertyAddress {
                selector: PROP_DEVICES,
                scope: SCOPE_GLOBAL,
                element: 0,
            };
            let mut size: u32 = 0;
            if AudioObjectGetPropertyDataSize(
                SYSTEM_OBJECT,
                &devices_addr,
                0,
                std::ptr::null(),
                &mut size,
            ) != 0
                || size == 0
            {
                return false;
            }
            let count = (size as usize) / std::mem::size_of::<u32>();
            let mut devices = vec![0u32; count];
            if AudioObjectGetPropertyData(
                SYSTEM_OBJECT,
                &devices_addr,
                0,
                std::ptr::null(),
                &mut size,
                devices.as_mut_ptr() as *mut c_void,
            ) != 0
            {
                return false;
            }
            for dev in devices {
                // 先确认该设备具备输入声道（排除纯扬声器/输出设备）。
                let stream_addr = AudioObjectPropertyAddress {
                    selector: PROP_STREAM_CONFIG,
                    scope: SCOPE_INPUT,
                    element: 0,
                };
                let mut stream_size: u32 = 0;
                if AudioObjectGetPropertyDataSize(
                    dev,
                    &stream_addr,
                    0,
                    std::ptr::null(),
                    &mut stream_size,
                ) != 0
                    || stream_size < 4
                {
                    continue;
                }
                let mut buf = vec![0u8; stream_size as usize];
                if AudioObjectGetPropertyData(
                    dev,
                    &stream_addr,
                    0,
                    std::ptr::null(),
                    &mut stream_size,
                    buf.as_mut_ptr() as *mut c_void,
                ) != 0
                {
                    continue;
                }
                let num_buffers = u32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]);
                if num_buffers == 0 {
                    continue;
                }
                // 再检查该输入设备是否正在被任意进程使用。
                let run_addr = AudioObjectPropertyAddress {
                    selector: PROP_RUNNING_SOMEWHERE,
                    scope: SCOPE_INPUT,
                    element: 0,
                };
                let mut running: u32 = 0;
                let mut run_size = std::mem::size_of::<u32>() as u32;
                if AudioObjectGetPropertyData(
                    dev,
                    &run_addr,
                    0,
                    std::ptr::null(),
                    &mut run_size,
                    &mut running as *mut u32 as *mut c_void,
                ) == 0
                    && running != 0
                {
                    return true;
                }
            }
            false
        }
    }

    fn is_display_captured() -> bool {
        unsafe { CGDisplayIsCaptured(CGMainDisplayID()) != 0 }
    }

    pub fn sample() -> SystemProbe {
        let meeting_reason = if is_microphone_active() {
            Some("mic".to_string())
        } else if is_display_captured() {
            Some("presentation".to_string())
        } else {
            None
        };
        SystemProbe {
            idle_seconds: idle_seconds(),
            screen_locked: is_screen_locked(),
            display_sleep_prevented: is_display_sleep_prevented(),
            meeting_reason,
        }
    }
}

#[cfg(all(feature = "desktop", target_os = "windows"))]
mod win {
    use super::SystemProbe;

    #[repr(C)]
    struct LASTINPUTINFO {
        cb_size: u32,
        dw_time: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetLastInputInfo(plii: *mut LASTINPUTINFO) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetTickCount() -> u32;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHQueryUserNotificationState(pquns: *mut i32) -> i32;
    }

    fn idle_seconds() -> u64 {
        unsafe {
            let mut info = LASTINPUTINFO {
                cb_size: std::mem::size_of::<LASTINPUTINFO>() as u32,
                dw_time: 0,
            };
            if GetLastInputInfo(&mut info) == 0 {
                return 0;
            }
            (GetTickCount().wrapping_sub(info.dw_time) / 1000) as u64
        }
    }

    fn detect_meeting_reason() -> Option<String> {
        unsafe {
            let mut state: i32 = 0;
            if SHQueryUserNotificationState(&mut state) == 0 {
                // 2 = QUNS_BUSY, 3 = QUNS_RUNNING_D3D_FULL_SCREEN, 4 = QUNS_PRESENTATION_MODE
                if matches!(state, 2 | 3 | 4) {
                    return Some("presentation".to_string());
                }
            }
        }
        None
    }

    pub fn sample() -> SystemProbe {
        SystemProbe {
            idle_seconds: idle_seconds(),
            screen_locked: false,
            display_sleep_prevented: false,
            meeting_reason: detect_meeting_reason(),
        }
    }
}
