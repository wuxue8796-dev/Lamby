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
    // 2026-12-15：当前前台应用名（零权限只读），供应用级自动静默名单与本机诊断使用。
    pub frontmost_app: Option<String>,
}

/// 传感状态机配置（来自 Store::settings）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresenceConfig {
    pub auto_meeting_dnd: bool,
    pub idle_reset_enabled: bool,
    pub away_threshold_secs: u64,
    pub sleepy_threshold_secs: u64,
    pub pause_focus_on_away: bool,
    // 2026-12-15：前台应用自动静默名单（大小写无关匹配，如 Zoom / OBS / Keynote）。
    pub quiet_apps: Vec<String>,
}

impl Default for PresenceConfig {
    fn default() -> Self {
        Self {
            auto_meeting_dnd: true,
            idle_reset_enabled: true,
            away_threshold_secs: 300,
            sleepy_threshold_secs: 180,
            pause_focus_on_away: false,
            quiet_apps: Vec::new(),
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
    // 2026-12-14：修正 3 处状态机精度：
    //   1) sleepy_threshold 不超过 away_threshold，避免用户调低离开阈值后永远无法进入瞌睡态；
    //   2) 离开工位/锁屏（away_active=true）期间保持 system_sleepy=true，避免离开满 5 分钟后小羊突然「睁眼醒来」；
    //   3) 回归判定改为 !screen_locked && idle_seconds < away_threshold，避免用户动一下鼠标后看屏幕超过 5s 导致 away_active 卡死。
    pub fn update(
        &mut self,
        probe: &SystemProbe,
        cfg: &PresenceConfig,
        now: DateTime<Local>,
    ) -> PresenceEvents {
        let mut events = PresenceEvents::default();
        let away_threshold = cfg.away_threshold_secs.max(60);
        let sleepy_threshold = cfg.sleepy_threshold_secs.max(30).min(away_threshold);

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
            // 仅在未锁屏且系统空闲秒数回落到阈值以下时结算回归（后台防息屏唤醒不会让 idle_seconds 回落，避免误结算）。
            let actively_returned = !probe.screen_locked && probe.idle_seconds < away_threshold;
            if actively_returned {
                let away_secs = (now - since).num_seconds().max(0) as u64;
                self.away_since = None;
                self.paused_focus_for_current_away = false;
                if cfg.idle_reset_enabled && away_secs >= away_threshold {
                    events.returned_from_away_secs = Some(away_secs);
                }
            }
        }

        let quiet_app_hit = probe.frontmost_app.as_deref().and_then(|front| {
            let front_lower = front.trim().to_ascii_lowercase();
            if front_lower.is_empty() {
                return None;
            }
            cfg.quiet_apps.iter().find_map(|entry| {
                let needle = entry.trim().to_ascii_lowercase();
                if !needle.is_empty() && front_lower.contains(&needle) {
                    Some(format!("app:{}", front.trim()))
                } else {
                    None
                }
            })
        });
        let auto_dnd_reason = if cfg.auto_meeting_dnd && probe.meeting_reason.is_some() {
            probe.meeting_reason.clone()
        } else {
            quiet_app_hit
        };
        let away_active = self.away_since.is_some();
        let system_sleepy = away_active
            || (!probe.screen_locked
                && !probe.display_sleep_prevented
                && probe.idle_seconds >= sleepy_threshold);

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
        // 2026-12-14：使用 kCGEventSourceStateHIDSystemState(1) 仅统计真实物理键鼠/触控板空闲时长，排除合成事件干扰。
        const K_CG_EVENT_SOURCE_STATE_HID_SYSTEM_STATE: i32 = 1;
        let secs = unsafe {
            CGEventSourceSecondsSinceLastEventType(
                K_CG_EVENT_SOURCE_STATE_HID_SYSTEM_STATE,
                u32::MAX,
            )
        };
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
    // 2026-12-14：优先使用 macOS 14.2+ 进程级输入态（kAudioProcessPropertyIsRunningInput）精准区分麦克风采集与耳机/扬声器播放，
    // 彻底避免佩戴 AirPods / USB 耳机听音乐或开白噪音时误判为「开会中」；旧系统回退设备查询并排除复合输出设备。
    fn is_microphone_active() -> bool {
        const SYSTEM_OBJECT: u32 = 1;
        const PROP_PROCESS_LIST: u32 = 0x7072_7323; // 'prs#'
        const PROP_PROCESS_RUNNING_INPUT: u32 = 0x7069_7269; // 'piri'
        const PROP_DEVICES: u32 = 0x6465_7623; // 'dev#'
        const SCOPE_GLOBAL: u32 = 0x676c_6f62; // 'glob'
        const SCOPE_INPUT: u32 = 0x696e_7074; // 'inpt'
        const SCOPE_OUTPUT: u32 = 0x6f75_7470; // 'outp'
        const PROP_STREAM_CONFIG: u32 = 0x736c_6179; // 'slay'
        const PROP_RUNNING_SOMEWHERE: u32 = 0x676f_6e65; // 'gone'

        unsafe {
            // 路径 1：macOS 14.2+ 精准查询每个 CoreAudio 客户端进程的活跃输入流标志。
            let proc_list_addr = AudioObjectPropertyAddress {
                selector: PROP_PROCESS_LIST,
                scope: SCOPE_GLOBAL,
                element: 0,
            };
            let mut proc_size: u32 = 0;
            if AudioObjectGetPropertyDataSize(
                SYSTEM_OBJECT,
                &proc_list_addr,
                0,
                std::ptr::null(),
                &mut proc_size,
            ) == 0
            {
                let count = (proc_size as usize) / std::mem::size_of::<u32>();
                if count == 0 {
                    return false;
                }
                let mut procs = vec![0u32; count];
                if AudioObjectGetPropertyData(
                    SYSTEM_OBJECT,
                    &proc_list_addr,
                    0,
                    std::ptr::null(),
                    &mut proc_size,
                    procs.as_mut_ptr() as *mut c_void,
                ) == 0
                {
                    let input_addr = AudioObjectPropertyAddress {
                        selector: PROP_PROCESS_RUNNING_INPUT,
                        scope: SCOPE_GLOBAL,
                        element: 0,
                    };
                    for proc_id in procs {
                        let mut running_input: u32 = 0;
                        let mut run_size = std::mem::size_of::<u32>() as u32;
                        if AudioObjectGetPropertyData(
                            proc_id,
                            &input_addr,
                            0,
                            std::ptr::null(),
                            &mut run_size,
                            &mut running_input as *mut u32 as *mut c_void,
                        ) == 0
                            && running_input != 0
                        {
                            return true;
                        }
                    }
                    return false;
                }
            }

            // 路径 2（兼容旧版 macOS）：仅检查纯输入设备（有输入声道且无输出声道），避免耳机播放触发复合设备误报。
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
            let count_buffers = |dev: u32, scope: u32| -> u32 {
                let stream_addr = AudioObjectPropertyAddress {
                    selector: PROP_STREAM_CONFIG,
                    scope,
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
                    return 0;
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
                    return 0;
                }
                u32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]])
            };
            for dev in devices {
                if count_buffers(dev, SCOPE_INPUT) == 0 || count_buffers(dev, SCOPE_OUTPUT) > 0 {
                    continue;
                }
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
        // 2026-12-15：零权限获取 macOS 当前前台应用名（NSWorkspace.sharedWorkspace.frontmostApplication.localizedName）。
        fn frontmost_app_name() -> Option<String> {
            #[link(name = "objc")]
            unsafe extern "C" {
                fn objc_getClass(name: *const c_char) -> Ptr;
                fn sel_registerName(name: *const c_char) -> *mut c_void;
                fn objc_msgSend();
            }
            unsafe {
                let send0: unsafe extern "C" fn(Ptr, *mut c_void) -> Ptr =
                    std::mem::transmute(objc_msgSend as *const ());
                let send_utf8: unsafe extern "C" fn(Ptr, *mut c_void) -> *const c_char =
                    std::mem::transmute(objc_msgSend as *const ());
                let cls = objc_getClass(c"NSWorkspace".as_ptr());
                if cls.is_null() {
                    return None;
                }
                let ws = send0(cls, sel_registerName(c"sharedWorkspace".as_ptr()));
                if ws.is_null() {
                    return None;
                }
                let app = send0(ws, sel_registerName(c"frontmostApplication".as_ptr()));
                if app.is_null() {
                    return None;
                }
                let ns_name = send0(app, sel_registerName(c"localizedName".as_ptr()));
                if ns_name.is_null() {
                    return None;
                }
                let cstr = send_utf8(ns_name, sel_registerName(c"UTF8String".as_ptr()));
                if cstr.is_null() {
                    return None;
                }
                let name = CStr::from_ptr(cstr).to_string_lossy().trim().to_string();
                (!name.is_empty()).then_some(name)
            }
        }

        SystemProbe {
            idle_seconds: idle_seconds(),
            screen_locked: is_screen_locked(),
            display_sleep_prevented: is_display_sleep_prevented(),
            meeting_reason,
            frontmost_app: frontmost_app_name(),
        }
    }
}

#[cfg(all(feature = "desktop", target_os = "windows"))]
mod win {
    use super::SystemProbe;
    use std::ffi::c_void;

    #[repr(C)]
    struct LASTINPUTINFO {
        cb_size: u32,
        dw_time: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetLastInputInfo(plii: *mut LASTINPUTINFO) -> i32;
        fn GetForegroundWindow() -> *mut c_void;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, lpdw_process_id: *mut u32) -> u32;
        fn OpenInputDesktop(dw_flags: u32, f_inherit: i32, dw_desired_access: u32) -> *mut c_void;
        fn CloseDesktop(h_desktop: *mut c_void) -> i32;
        fn GetUserObjectInformationW(
            h_obj: *mut c_void,
            n_index: i32,
            pv_info: *mut c_void,
            n_length: u32,
            lpn_length_needed: *mut u32,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetTickCount() -> u32;
        fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32) -> *mut c_void;
        fn QueryFullProcessImageNameW(
            h_process: *mut c_void,
            dw_flags: u32,
            lp_exe_name: *mut u16,
            lpdw_size: *mut u32,
        ) -> i32;
        fn CloseHandle(h_object: *mut c_void) -> i32;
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

    // 2026-12-14：补齐 Windows 锁屏态零权限检测（锁屏时活动桌面切换至 Winlogon 或 OpenInputDesktop 返回空）。
    fn is_screen_locked() -> bool {
        const DESKTOP_READOBJECTS: u32 = 0x0001;
        const UOI_NAME: i32 = 2;
        unsafe {
            let desk = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
            if desk.is_null() {
                return true;
            }
            let mut buf = [0u16; 64];
            let mut needed: u32 = 0;
            let ok = GetUserObjectInformationW(
                desk,
                UOI_NAME,
                buf.as_mut_ptr() as *mut c_void,
                (buf.len() * std::mem::size_of::<u16>()) as u32,
                &mut needed,
            );
            CloseDesktop(desk);
            if ok == 0 {
                return false;
            }
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let name = String::from_utf16_lossy(&buf[..len]);
            !name.eq_ignore_ascii_case("Default")
        }
    }

    fn query_notification_state() -> i32 {
        let mut state: i32 = 0;
        unsafe {
            if SHQueryUserNotificationState(&mut state) == 0 {
                state
            } else {
                0
            }
        }
    }

    // 2026-12-15：零权限读取 Windows 当前前台窗口进程名，用于应用级自动静默。
    fn frontmost_app_name() -> Option<String> {
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return None;
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 {
                return None;
            }
            let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if proc.is_null() {
                return None;
            }
            let mut buf = [0u16; 260];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(proc, 0, buf.as_mut_ptr(), &mut size);
            CloseHandle(proc);
            if ok == 0 || size == 0 {
                return None;
            }
            let full = String::from_utf16_lossy(&buf[..size as usize]);
            std::path::Path::new(&full)
                .file_stem()
                .and_then(|s| s.to_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        }
    }

    pub fn sample() -> SystemProbe {
        let state = query_notification_state();
        // 2 = QUNS_BUSY, 3 = QUNS_RUNNING_D3D_FULL_SCREEN, 4 = QUNS_PRESENTATION_MODE
        let busy_or_fullscreen = matches!(state, 2 | 3 | 4);
        let meeting_reason = if busy_or_fullscreen {
            Some("presentation".to_string())
        } else {
            None
        };
        SystemProbe {
            idle_seconds: idle_seconds(),
            screen_locked: is_screen_locked(),
            // 2026-12-14：Windows 全屏播放/演示态视作防息屏，避免看全屏视频时误判离开工位。
            display_sleep_prevented: busy_or_fullscreen,
            meeting_reason,
            frontmost_app: frontmost_app_name(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PresenceConfig, PresenceTracker, SystemProbe};
    use chrono::Local;

    // 2026-12-15：校验应用级静默名单可独立于会议检测触发，切走后自动恢复。
    #[test]
    fn quiet_apps_trigger_auto_dnd_and_recover_when_switching_away() {
        let mut tracker = PresenceTracker::default();
        let cfg = PresenceConfig {
            auto_meeting_dnd: false,
            quiet_apps: vec!["Keynote".into(), "OBS".into()],
            ..PresenceConfig::default()
        };
        let now = Local::now();
        let ev1 = tracker.update(
            &SystemProbe {
                frontmost_app: Some("OBS Studio".into()),
                ..SystemProbe::default()
            },
            &cfg,
            now,
        );
        assert!(ev1.state_changed);
        assert_eq!(
            tracker.state().auto_dnd_reason.as_deref(),
            Some("app:OBS Studio")
        );

        let ev2 = tracker.update(
            &SystemProbe {
                frontmost_app: Some("Cursor".into()),
                ..SystemProbe::default()
            },
            &cfg,
            now,
        );
        assert!(ev2.state_changed);
        assert_eq!(tracker.state().auto_dnd_reason, None);
    }
}
