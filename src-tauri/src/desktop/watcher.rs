// 2026-12-14：从 desktop.rs 拆出后台守护线程（外部提醒 Socket/TCP、Herdr 退避轮询与耗时统计、1s/2s 自适应 tick-state 推送、透明区动态点击穿透）。
use crate::integrations::{self, AgentActivity, ExternalAlert, WorkingAgent};
use chrono::{Local, Timelike};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read},
    path::PathBuf,
    sync::atomic::Ordering,
    time::Duration,
};
use tauri::{Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use super::{
    error, handle_control_command, new_hidden_command, now_epoch_ms, push_and_notify,
    reconcile_herdr_queue, sync_tray_title, update_cli_working, update_herdr_activity,
    update_passive_activity, window, AgentActivityState, Backend, DiagnosticsState,
    DoneDeduperState, IntegrationState,
};

// 2026-12-01：接收外部通知后按短窗口去重并推送到气泡与系统通知。
// 2026-12-14：支持 --status working 记起始时间，done 到来时自动计算单次任务耗时（duration_secs）。
// 2026-12-15：working 态保存完整 WorkingAgent 明细（含项目名、来源应用与 cwd），供多 Agent 微看板展示与跳窗。
fn dispatch_incoming_alert(sock_handle: &tauri::AppHandle, mut alert: ExternalAlert) {
    let cli_key = format!(
        "{}:{}",
        alert.source,
        alert
            .terminal_id
            .as_deref()
            .or(alert.cwd.as_deref())
            .unwrap_or("")
    );
    if alert.status == "working" {
        let label = match alert.source.as_str() {
            "claude" => "Claude",
            "codex" => "Codex",
            "gemini" => "Gemini",
            "cursor" => "Cursor",
            "opencode" => "OpenCode",
            "herdr" => "Herdr",
            _ => "Agent",
        }
        .to_string();
        let project = alert
            .cwd
            .as_deref()
            .and_then(integrations::project_label_from_cwd)
            .or_else(|| {
                let ctx = alert.context.trim();
                (!ctx.is_empty()).then(|| ctx.to_string())
            })
            .unwrap_or_else(|| label.clone());
        let item = WorkingAgent {
            id: format!("cli:{cli_key}"),
            source: alert.source.clone(),
            app: label,
            project,
            title: alert.title.clone(),
            started_at_ms: now_epoch_ms(),
            terminal_id: alert.terminal_id.clone(),
            app_name: alert.app_name.clone(),
            cwd: alert.cwd.clone(),
        };
        update_cli_working(sock_handle, cli_key, Some(item));
        return;
    }
    let elapsed_secs = update_cli_working(sock_handle, cli_key, None);
    if alert.status == "done" && alert.duration_secs.is_none() {
        alert.duration_secs = elapsed_secs;
    }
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

pub fn start_notification_listener(app: &tauri::AppHandle, app_dir: PathBuf) {
    #[cfg(unix)]
    {
        let sock_handle = app.clone();
        let sock_file = integrations::socket_path(&app_dir);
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
                    let trimmed = line.trim();
                    if let Some(cmd) = integrations::parse_control_command(trimmed, None) {
                        handle_control_command(&sock_handle, &cmd);
                        continue;
                    }
                    let enabled = sock_handle
                        .state::<IntegrationState>()
                        .0
                        .lock()
                        .map(|c| c.enabled)
                        .unwrap_or(true);
                    if enabled {
                        if let Ok(alert) = integrations::build_alert_from_line(trimmed) {
                            dispatch_incoming_alert(&sock_handle, alert);
                        }
                    }
                }
            }
        });
    }

    #[cfg(windows)]
    {
        let tcp_handle = app.clone();
        let ep_path = integrations::endpoint_file_path(&app_dir);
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
                    let trimmed = line.trim();
                    if let Some(cmd) = integrations::parse_control_command(trimmed, Some(&token)) {
                        handle_control_command(&tcp_handle, &cmd);
                        continue;
                    }
                    let enabled = tcp_handle
                        .state::<IntegrationState>()
                        .0
                        .lock()
                        .map(|c| c.enabled)
                        .unwrap_or(true);
                    if enabled {
                        if let Ok(alert) =
                            integrations::build_alert_from_tcp_line(trimmed, &token)
                        {
                            dispatch_incoming_alert(&tcp_handle, alert);
                        }
                    }
                }
            }
        });
    }
}

pub fn start_herdr_poller(app: &tauri::AppHandle) {
    let herdr_handle = app.clone();
    std::thread::spawn(move || {
        let home = integrations::user_home_dir();
        let herdr_app_home = std::env::var("HERDR_APP_HOME").ok();
        let path_env = std::env::var("PATH").ok();
        let mut prev_states: HashMap<String, String> = HashMap::new();
        let mut working_started_at: HashMap<String, u64> = HashMap::new();
        let mut initialized = false;
        let mut cached_custom_key = String::new();
        let mut cached_herdr_bin: Option<PathBuf> = None;
        let mut cached_hc_bin: Option<PathBuf> = None;
        let mut bin_probe_countdown = 0u32;
        let mut consecutive_idle_polls = 0u32;
        let mut consecutive_failures = 0u32;
        let mut sleep_secs = 2u64;
        loop {
            if let Ok(mut d) = herdr_handle.state::<DiagnosticsState>().0.lock() {
                d.herdr_poll_secs = sleep_secs;
            }
            std::thread::sleep(Duration::from_secs(sleep_secs));
            let cfg = herdr_handle
                .state::<IntegrationState>()
                .0
                .lock()
                .map(|c| c.clone())
                .unwrap_or_default();
            // 2026-12-15：若开启了零配置只读 Session 兜底，顺带轻量检查本机近期活跃会话 mtime。
            if cfg.enabled && cfg.passive_session_watch {
                if let Some(ref h) = home {
                    let passive = integrations::probe_passive_sessions(h, now_epoch_ms());
                    update_passive_activity(&herdr_handle, passive);
                }
            } else {
                update_passive_activity(&herdr_handle, Vec::new());
            }
            let watch_enabled = cfg.enabled && cfg.herdr_watch;
            if !watch_enabled {
                prev_states.clear();
                working_started_at.clear();
                initialized = false;
                consecutive_idle_polls = 0;
                consecutive_failures = 0;
                reconcile_herdr_queue(&herdr_handle, &[], true);
                update_herdr_activity(&herdr_handle, AgentActivity::default());
                sleep_secs = integrations::next_herdr_poll_secs(false, false, false, 0);
                continue;
            }
            let sock_exists =
                integrations::herdr_socket_path(home.as_deref(), herdr_app_home.as_deref())
                    .is_some_and(|p| p.exists());
            if !sock_exists {
                prev_states.clear();
                working_started_at.clear();
                initialized = false;
                consecutive_idle_polls = 0;
                consecutive_failures = 0;
                reconcile_herdr_queue(&herdr_handle, &[], true);
                update_herdr_activity(&herdr_handle, AgentActivity::default());
                sleep_secs = integrations::next_herdr_poll_secs(true, false, false, 0);
                continue;
            }
            if cfg.custom_herdr_bin != cached_custom_key {
                cached_custom_key = cfg.custom_herdr_bin.clone();
                cached_herdr_bin = None;
                cached_hc_bin = None;
                bin_probe_countdown = 0;
            }
            if cached_herdr_bin.is_none() {
                if bin_probe_countdown == 0 {
                    cached_herdr_bin = integrations::detect_herdr_bin(
                        &cfg.custom_herdr_bin,
                        home.as_deref(),
                        path_env.as_deref(),
                    );
                    cached_hc_bin = None;
                    bin_probe_countdown = if cached_herdr_bin.is_some() { 0 } else { 4 };
                } else {
                    bin_probe_countdown -= 1;
                }
            }
            let Some(bin) = cached_herdr_bin.clone() else {
                update_herdr_activity(&herdr_handle, AgentActivity::default());
                sleep_secs = 8;
                continue;
            };
            let ls_out = new_hidden_command(&bin).arg("ls").output();
            let Ok(out) = ls_out else {
                cached_herdr_bin = None;
                cached_hc_bin = None;
                consecutive_failures = consecutive_failures.saturating_add(1);
                if consecutive_failures >= 2 {
                    prev_states.clear();
                    working_started_at.clear();
                    initialized = false;
                    reconcile_herdr_queue(&herdr_handle, &[], true);
                    update_herdr_activity(&herdr_handle, AgentActivity::default());
                }
                sleep_secs = 8;
                continue;
            };
            if !out.status.success() {
                consecutive_failures = consecutive_failures.saturating_add(1);
                if consecutive_failures >= 2 {
                    prev_states.clear();
                    working_started_at.clear();
                    initialized = false;
                    reconcile_herdr_queue(&herdr_handle, &[], true);
                    update_herdr_activity(&herdr_handle, AgentActivity::default());
                }
                sleep_secs = 8;
                continue;
            }
            let Ok(text) = String::from_utf8(out.stdout) else {
                sleep_secs = 6;
                continue;
            };
            let Ok(current) = integrations::parse_herdr_ls(&text) else {
                sleep_secs = 6;
                continue;
            };
            consecutive_failures = 0;
            let now_ms = now_epoch_ms();
            for item in &current {
                if item.status == "working" {
                    working_started_at
                        .entry(item.terminal.clone())
                        .or_insert(now_ms);
                }
            }
            let activity =
                integrations::summarize_herdr_working_with_starts(&current, &working_started_at, now_ms);
            let has_active_agents =
                activity.working_count > 0 || current.iter().any(|s| s.status == "blocked");
            if has_active_agents {
                consecutive_idle_polls = 0;
            } else {
                consecutive_idle_polls = consecutive_idle_polls.saturating_add(1);
            }
            update_herdr_activity(&herdr_handle, activity);
            let new_alerts = integrations::diff_herdr_states(
                &mut prev_states,
                &mut initialized,
                &current,
                &Local::now().to_rfc3339(),
            );
            let reconciled = reconcile_herdr_queue(&herdr_handle, &current, false);
            let mut pushed_any = false;
            if !new_alerts.is_empty() {
                if cached_hc_bin.is_none() {
                    cached_hc_bin = integrations::detect_hc_bin(
                        Some(&bin),
                        home.as_deref(),
                        path_env.as_deref(),
                    );
                }
                for mut alert in new_alerts {
                    if alert.status == "done" {
                        if let Some(ref tid) = alert.terminal_id {
                            if let Some(start_ms) = working_started_at.remove(tid) {
                                let secs = now_ms.saturating_sub(start_ms) / 1000;
                                if (1..=86_400).contains(&secs) {
                                    alert.duration_secs = Some(secs);
                                }
                            }
                            let should_emit = herdr_handle
                                .state::<DoneDeduperState>()
                                .0
                                .lock()
                                .map(|mut d| d.should_emit_herdr_done(tid, now_ms))
                                .unwrap_or(true);
                            if !should_emit {
                                continue;
                            }
                        }
                    }
                    if let (Some(ref hc), Some(tid)) =
                        (&cached_hc_bin, alert.terminal_id.as_deref())
                    {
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
                                    .map(|raw| {
                                        integrations::extract_terminal_snippet(&raw, &alert.status)
                                    })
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
            }
            // 清理已关闭终端的计时起点。
            let alive_tids: std::collections::HashSet<&str> =
                current.iter().map(|s| s.terminal.as_str()).collect();
            working_started_at.retain(|tid, _| alive_tids.contains(tid.as_str()));
            if !pushed_any {
                if let Some(list) = reconciled {
                    let _ = herdr_handle.emit("external-alerts", &list);
                }
            }
            sleep_secs = integrations::next_herdr_poll_secs(
                true,
                true,
                has_active_agents,
                consecutive_idle_polls,
            );
        }
    });
}

// 2026-12-14：主后台计时与无感传感守护线程——有活跃计时 1s 步进，闲置自动降频至 2s；常规状态变化仅推送 ~300B 的 tick-state。
pub fn start_tick_watcher(app: &tauri::AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        let mut elapsed_secs = 0u64;
        let mut last_reminder_id = String::new();
        let mut cached_reminder: Option<crate::features::Reminder> = None;
        let mut last_reminder_minute = u32::MAX;
        loop {
            let active_timer = handle
                .state::<Backend>()
                .0
                .lock()
                .map(|s| s.has_active_timer())
                .unwrap_or(false);
            let step_secs = if active_timer { 1 } else { 2 };
            std::thread::sleep(Duration::from_secs(step_secs));
            elapsed_secs = elapsed_secs.saturating_add(step_secs);

            // 每 2 秒采样一次系统无感传感（闲置步长本身即 2s，专注步长 1s 时每 2 次采一次）。
            let probe = if step_secs >= 2 || elapsed_secs % 2 == 0 {
                let p = crate::presence::sample_system_probe();
                if let Ok(mut d) = handle.state::<DiagnosticsState>().0.lock() {
                    d.last_probe = p.clone();
                }
                Some(p)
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
                let dnd_active = s.is_dnd_active(now);
                let away_active = s.is_away_active();
                let notifications_enabled = s.settings.notifications_enabled;
                let current_minute = now.minute();
                let check_reminder = current_minute != last_reminder_minute
                    || elapsed_secs % 16 == 0
                    || events.state_changed
                    || presence_events.state_changed;
                let mut reminder_changed = false;
                if check_reminder {
                    last_reminder_minute = current_minute;
                    let current_reminder = if dnd_active || away_active {
                        None
                    } else {
                        s.reminder(now)?
                    };
                    let reminder_id = current_reminder
                        .as_ref()
                        .map(|r| r.id.clone())
                        .unwrap_or_default();
                    reminder_changed = reminder_id != last_reminder_id;
                    if notifications_enabled && !dnd_active && reminder_changed {
                        if let Some(r) = &current_reminder {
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
                    last_reminder_id = reminder_id;
                    cached_reminder = current_reminder;
                }
                if notifications_enabled && !dnd_active {
                    if events.water_due {
                        let _ = handle
                            .notification()
                            .builder()
                            .title("羊小隅")
                            .body("喝口水吧，小羊在等你。")
                            .show();
                    }
                    if events.eye_care_due {
                        let _ = handle
                            .notification()
                            .builder()
                            .title("羊小隅 · 护眼提醒")
                            .body("远眺 20 秒，让眼睛轻松一下。")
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

                let need_full_snapshot = events.day_rolled_over || events.focus_finished;
                let need_tick_state = !need_full_snapshot
                    && (events.state_changed
                        || events.water_due
                        || events.eye_care_due
                        || events.open_break_overlay
                        || events.lock_screen
                        || events.break_finished
                        || presence_events.state_changed
                        || presence_events.returned_from_away_secs.is_some()
                        || presence_events.should_pause_focus
                        || reminder_changed);

                if need_full_snapshot {
                    let v = s.snapshot(now)?;
                    handle.emit("snapshot", &v).map_err(error)?;
                } else if need_tick_state {
                    let ts = s.tick_state(now, cached_reminder.clone())?;
                    handle.emit("tick-state", &ts).map_err(error)?;
                }
                Ok((
                    events.lock_screen,
                    events.open_break_overlay,
                    events.break_finished,
                    need_full_snapshot || need_tick_state,
                ))
            });

            // 同步定期修剪 CLI working 过期会话，避免长时间无 Herdr 时绿点残留。
            if elapsed_secs % 10 == 0 {
                let expired_activity = handle
                    .state::<AgentActivityState>()
                    .0
                    .lock()
                    .ok()
                    .and_then(|mut t| {
                        let snap = t.snapshot(now_epoch_ms());
                        if t.last_emitted != snap {
                            t.last_emitted = snap.clone();
                            Some(snap)
                        } else {
                            None
                        }
                    });
                if let Some(act) = expired_activity {
                    let _ = handle.emit("agent-activity", &act);
                    sync_tray_title(&handle);
                }
            }

            match result {
                Ok((do_lock, do_overlay, break_done, state_updated)) => {
                    if state_updated {
                        sync_tray_title(&handle);
                    }
                    if do_lock {
                        if let Err(e) = window::lock_screen_now() {
                            let _ = handle.emit("backend-error", e);
                        }
                    } else if do_overlay {
                        if let Err(e) = window::open_break_overlays(&handle, false) {
                            let _ = handle.emit("backend-error", e);
                        }
                    } else if break_done {
                        window::close_break_overlays(&handle);
                    }
                }
                Err(e) => {
                    let _ = handle.emit("backend-error", e);
                }
            }
        }
    });
}

// 2026-12-14：轻量透明区域点击穿透守护线程——仅在收起且未离开工位时以 40ms 精度检测光标，透明空白区完全放行点击给背后窗口。
pub fn start_click_through_watcher(app: &tauri::AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || loop {
        let should_poll_fast = !window::OVERLAY_ACTIVE.load(Ordering::SeqCst)
            && handle
                .state::<window::HitRegionsState>()
                .0
                .lock()
                .map(|g| g.passthrough_enabled && !g.regions.is_empty())
                .unwrap_or(false)
            && !handle
                .state::<Backend>()
                .0
                .lock()
                .map(|s| s.is_away_active())
                .unwrap_or(false);

        if should_poll_fast {
            window::sync_click_through(&handle);
            std::thread::sleep(Duration::from_millis(40));
        } else {
            std::thread::sleep(Duration::from_millis(250));
        }
    });
}
