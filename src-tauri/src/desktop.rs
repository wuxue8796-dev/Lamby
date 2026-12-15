// 2026-12-14：拆分 window / watcher / skins 子模块；新增透明区点击穿透、自定义皮肤包、本机诊断与非 Herdr 终端唤起。
// 2026-12-01：接入外部任务通知 Socket、Herdr 状态轮询与配置指令。
// 2026-11-30：原生窗口、托盘与后台计时；形象切换不影响业务状态。
mod skins;
mod watcher;
mod window;

use crate::integrations::{
    self, AgentActivity, ExternalAlert, IntegrationConfig, IntegrationStatus, WorkingAgent,
};
use crate::presence::SystemProbe;
use crate::store::{Action, Snapshot, Store};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    process::Command,
    sync::{atomic::Ordering, Mutex},
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, State, WindowEvent,
};
use tauri_plugin_notification::NotificationExt;

use skins::CustomSkin;
use window::{HitRect, HitRegionTracker, HitRegionsState};

// 2026-12-01：Windows 后台子进程隐藏控制台窗口，避免轮询 Herdr/语音合成时闪烁黑框。
pub(super) fn new_hidden_command<S: AsRef<std::ffi::OsStr>>(program: S) -> Command {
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
// 2026-12-03：托管实时运行中的 AI Agent 活跃态（Herdr 实时快照 + CLI working 临时会话 + 可选只读 Session 兜底），驱动小羊绿呼吸点与进行中微看板。
pub struct AgentActivityState(pub Mutex<AgentActivityTracker>);
#[derive(Default)]
pub struct AgentActivityTracker {
    pub herdr: AgentActivity,
    // key -> (WorkingAgent, expires_ms)
    pub cli_working: HashMap<String, (WorkingAgent, u64)>,
    pub passive_working: Vec<WorkingAgent>,
    pub last_emitted: AgentActivity,
}
impl AgentActivityTracker {
    pub fn snapshot(&mut self, now_ms: u64) -> AgentActivity {
        self.cli_working.retain(|_, (_, exp)| *exp > now_ms);
        let mut working_items: Vec<WorkingAgent> = self.herdr.working_items.clone();
        let mut working_apps = self.herdr.working_apps.clone();
        for (item, _) in self.cli_working.values() {
            working_items.push(item.clone());
            if !working_apps.contains(&item.app) {
                working_apps.push(item.app.clone());
            }
        }
        // 只读 Session 兜底仅补足尚未被 Hook / Herdr 覆盖的同类来源，避免重复计数
        let active_sources: std::collections::HashSet<String> = working_items
            .iter()
            .map(|i| i.source.to_ascii_lowercase())
            .collect();
        for p in &self.passive_working {
            if !active_sources.contains(&p.source.to_ascii_lowercase()) {
                working_items.push(p.clone());
                if !working_apps.contains(&p.app) {
                    working_apps.push(p.app.clone());
                }
            }
        }
        working_items.sort_by_key(|i| i.started_at_ms);
        let working_count = working_items.len().min(99);
        if working_count == 0 {
            working_apps.clear();
        }
        AgentActivity {
            working_count,
            working_apps,
            working_items,
        }
    }
}
pub struct IntegrationState(pub Mutex<IntegrationConfig>);
pub struct DoneDeduperState(pub Mutex<integrations::DoneDeduper>);

// 2026-12-14：本机实时诊断快照（零联网、仅读状态，方便排查状态机/传感/点击穿透）。
#[derive(Default)]
pub struct DiagnosticsData {
    pub last_probe: SystemProbe,
    pub herdr_poll_secs: u64,
}
pub struct DiagnosticsState(pub Mutex<DiagnosticsData>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsSnapshot {
    pub idle_seconds: u64,
    pub screen_locked: bool,
    pub display_sleep_prevented: bool,
    pub meeting_reason: Option<String>,
    pub frontmost_app: Option<String>,
    pub auto_dnd_reason: Option<String>,
    pub away_active: bool,
    pub system_sleepy: bool,
    pub active_timer: bool,
    pub herdr_poll_secs: u64,
    pub working_count: usize,
    pub hit_regions_count: usize,
    pub click_through_active: bool,
    pub dock_edge: Option<String>,
}

pub(super) fn now_epoch_ms() -> u64 {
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

pub(super) fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn app_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(error)
}

#[tauri::command]
fn get_snapshot(state: State<'_, Backend>) -> Result<Snapshot, String> {
    state.0.lock().map_err(error)?.snapshot(Local::now())
}

#[tauri::command]
fn preview_break_overlay(app: tauri::AppHandle) -> Result<(), String> {
    window::open_break_overlays(&app, true)
}

#[tauri::command]
fn close_break_overlay(app: tauri::AppHandle) -> Result<(), String> {
    window::close_break_overlays(&app);
    Ok(())
}

// 2026-12-14：前端上报当前交互区域，由 Rust 动态切换透明空白区点击穿透。
#[tauri::command]
fn set_hit_regions(
    app: tauri::AppHandle,
    state: State<'_, HitRegionsState>,
    regions: Vec<HitRect>,
    passthrough_enabled: bool,
) -> Result<(), String> {
    {
        let mut guard = state.0.lock().map_err(error)?;
        guard.regions = regions;
        guard.passthrough_enabled = passthrough_enabled;
    }
    window::sync_click_through(&app);
    Ok(())
}

// 2026-12-14：扫描本地自定义皮肤包与打开皮肤目录。
#[tauri::command]
fn list_custom_skins(app: tauri::AppHandle) -> Result<Vec<CustomSkin>, String> {
    let dir = app_path(&app)?;
    Ok(skins::load_custom_skins(&dir))
}

#[tauri::command]
fn open_skins_folder(app: tauri::AppHandle) -> Result<String, String> {
    let dir = app_path(&app)?;
    let target = skins::ensure_skins_dir(&dir)?;
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("/usr/bin/open").arg(&target).spawn();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = new_hidden_command("explorer.exe").arg(&target).spawn();
    }
    Ok(target.to_string_lossy().to_string())
}

// 2026-12-15：一键导入 .zip / .lambyskin 皮肤包与生成规范皮肤模板。
#[tauri::command]
fn import_skin_zip(app: tauri::AppHandle, path: String) -> Result<Vec<CustomSkin>, String> {
    let dir = app_path(&app)?;
    let _ = skins::import_skin_zip(&dir, std::path::Path::new(&path))?;
    Ok(skins::load_custom_skins(&dir))
}

#[tauri::command]
fn create_skin_template(app: tauri::AppHandle) -> Result<String, String> {
    let dir = app_path(&app)?;
    let target = skins::create_skin_template(&dir)?;
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("/usr/bin/open").arg(&target).spawn();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = new_hidden_command("explorer.exe").arg(&target).spawn();
    }
    Ok(target.to_string_lossy().to_string())
}

// 2026-12-15：同步顶部菜单栏（Tray）极简常驻状态（仅在启用时显示专注分钟 / AI 运行数 / ! / 🌙，空闲时清空零占位）。
pub(super) fn sync_tray_title(app: &tauri::AppHandle) {
    #[cfg(target_os = "macos")]
    {
        let Some(tray) = app.tray_by_id("lamby-tray") else {
            return;
        };
        let (enabled, focus_min, dnd_active) = app
            .state::<Backend>()
            .0
            .lock()
            .map(|s| {
                let fmin = s.focus.as_ref().and_then(|f| {
                    if f.phase == "running" {
                        let rem = (f.planned_seconds - f.elapsed_seconds).max(0);
                        Some(((rem + 59) / 60).max(1))
                    } else {
                        None
                    }
                });
                (s.settings.tray_status_enabled, fmin, s.is_dnd_active(Local::now()))
            })
            .unwrap_or((false, None, false));
        if !enabled {
            let _ = tray.set_title(Some(""));
            return;
        }
        let has_blocked = app
            .state::<ExternalAlerts>()
            .0
            .lock()
            .map(|q| q.iter().any(|a| a.status == "blocked"))
            .unwrap_or(false);
        let working_count = app
            .state::<AgentActivityState>()
            .0
            .lock()
            .map(|mut t| t.snapshot(now_epoch_ms()).working_count)
            .unwrap_or(0);
        let title = if has_blocked {
            "!".to_string()
        } else if let Some(m) = focus_min {
            if working_count > 0 {
                format!("{m}m·{working_count}⚡")
            } else {
                format!("{m}m")
            }
        } else if working_count > 0 {
            format!("{working_count}⚡")
        } else if dnd_active {
            "🌙".to_string()
        } else {
            String::new()
        };
        let _ = tray.set_title(Some(title));
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
    }
}

// 2026-12-14：返回只读本机实时状态诊断信息，供设置页折叠诊断面板展示。
#[tauri::command]
fn get_diagnostics(
    app: tauri::AppHandle,
    store_state: State<'_, Backend>,
    diag_state: State<'_, DiagnosticsState>,
    activity_state: State<'_, AgentActivityState>,
    hit_state: State<'_, HitRegionsState>,
) -> Result<DiagnosticsSnapshot, String> {
    let (presence, active_timer) = {
        let store = store_state.0.lock().map_err(error)?;
        (store.presence_state(), store.has_active_timer())
    };
    let (probe, herdr_poll_secs) = {
        let d = diag_state.0.lock().map_err(error)?;
        (d.last_probe.clone(), d.herdr_poll_secs)
    };
    let working_count = activity_state
        .0
        .lock()
        .map_err(error)?
        .snapshot(now_epoch_ms())
        .working_count;
    let (hit_regions_count, click_through_active) = {
        let h = hit_state.0.lock().map_err(error)?;
        (h.regions.len(), h.last_ignored)
    };
    let dock_edge = app
        .get_webview_window("main")
        .and_then(|w| window::detect_dock_edge(&w).map(str::to_string));
    Ok(DiagnosticsSnapshot {
        idle_seconds: probe.idle_seconds,
        screen_locked: probe.screen_locked,
        display_sleep_prevented: probe.display_sleep_prevented,
        meeting_reason: probe.meeting_reason,
        frontmost_app: probe.frontmost_app,
        auto_dnd_reason: presence.auto_dnd_reason,
        away_active: presence.away_active,
        system_sleepy: presence.system_sleepy,
        active_timer,
        herdr_poll_secs,
        working_count,
        hit_regions_count,
        click_through_active,
        dock_edge,
    })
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
    sync_tray_title(&app);
    match trigger.as_deref() {
        Some("lock_screen") => window::lock_screen_now()?,
        Some("overlay") => window::open_break_overlays(&app, false)?,
        _ => {
            if snapshot
                .focus
                .as_ref()
                .is_none_or(|f| f.kind != "break" || f.phase == "finished")
            {
                window::close_break_overlays(&app);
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

pub(super) fn reconcile_herdr_queue(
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

pub(super) fn push_and_notify(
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
    sync_tray_title(app);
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
    sync_tray_title(&app);
    Ok(list)
}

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
    sync_tray_title(&app);
    Ok(empty)
}

#[tauri::command]
fn get_external_alert_history(
    state: State<'_, ExternalAlertHistory>,
) -> Result<Vec<ExternalAlert>, String> {
    Ok(state.0.lock().map_err(error)?.iter().cloned().collect())
}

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
        sync_tray_title(app);
    }
}

pub(super) fn update_herdr_activity(app: &tauri::AppHandle, herdr: AgentActivity) {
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

pub(super) fn update_passive_activity(app: &tauri::AppHandle, passive: Vec<WorkingAgent>) {
    let next = app
        .state::<AgentActivityState>()
        .0
        .lock()
        .ok()
        .map(|mut t| {
            t.passive_working = passive;
            t.snapshot(now_epoch_ms())
        });
    if let Some(activity) = next {
        emit_agent_activity_if_changed(app, activity);
    }
}

// 2026-12-14：返回清除 working 态时计算出的耗时秒数（供单次任务耗时展示）；2026-12-15 升级保存完整 WorkingAgent 明细供微看板使用。
pub(super) fn update_cli_working(
    app: &tauri::AppHandle,
    key: String,
    working: Option<WorkingAgent>,
) -> Option<u64> {
    let mut elapsed_secs = None;
    let next = app
        .state::<AgentActivityState>()
        .0
        .lock()
        .ok()
        .map(|mut t| {
            let now_ms = now_epoch_ms();
            if let Some(mut item) = working {
                let started_ms = t
                    .cli_working
                    .get(&key)
                    .map(|(w, _)| w.started_at_ms)
                    .unwrap_or(now_ms);
                item.started_at_ms = started_ms;
                t.cli_working.insert(key, (item, now_ms + 5 * 60 * 1000));
            } else if let Some((prev, _)) = t.cli_working.remove(&key) {
                let secs = now_ms.saturating_sub(prev.started_at_ms) / 1000;
                if (1..=86_400).contains(&secs) {
                    elapsed_secs = Some(secs);
                }
            }
            t.snapshot(now_ms)
        });
    if let Some(activity) = next {
        emit_agent_activity_if_changed(app, activity);
    }
    elapsed_secs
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

#[tauri::command]
fn get_autostart() -> Result<bool, String> {
    crate::autostart::is_enabled()
}

#[tauri::command]
fn set_autostart(enabled: bool) -> Result<bool, String> {
    crate::autostart::set_enabled(enabled)
}

// 2026-12-15：单一目标窗口聚焦入口（Herdr 精确终端优先；非 Herdr 优先按项目名 cwd 匹配 IDE/终端具体窗口，失败回退 open -a）。
fn focus_target_window(
    cfg: &State<'_, IntegrationState>,
    terminal_id: Option<String>,
    app_name: Option<String>,
    cwd: Option<String>,
) -> Result<(), String> {
    let tid = terminal_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let host_app = app_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let project = cwd
        .as_deref()
        .and_then(integrations::project_label_from_cwd);

    if let Some(ref terminal_id) = tid {
        let custom = cfg.0.lock().map_err(error)?.custom_herdr_bin.clone();
        let home = integrations::user_home_dir();
        let path_env = std::env::var("PATH").ok();
        let bin = integrations::detect_herdr_bin(&custom, home.as_deref(), path_env.as_deref())
            .ok_or_else(|| "未找到 herdr-app 命令，请在设置中确认 Herdr 路径".to_string())?;
        let out = new_hidden_command(&bin)
            .args(["do", "agent.focus", "--terminal", terminal_id])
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
        return Ok(());
    }

    if let Some(ref target_app) = host_app {
        if !integrations::is_safe_app_name(target_app) {
            return Err("无法识别目标应用名称".into());
        }
        #[cfg(target_os = "macos")]
        {
            let mut focused_specific = false;
            if let Some(ref proj) = project {
                let proc_name = match target_app.as_str() {
                    "Visual Studio Code" => "Code",
                    "iTerm" => "iTerm2",
                    other => other,
                };
                let script = r#"
on run argv
  set appName to item 1 of argv
  set procName to item 2 of argv
  set needle to item 3 of argv
  tell application appName to activate
  tell application "System Events"
    if exists process procName then
      tell process procName
        set frontmost to true
        repeat with w in windows
          try
            if (name of w) contains needle then
              perform action "AXRaise" of w
              return "ok"
            end if
          end try
        end repeat
      end tell
    end if
  end tell
  return "fallback"
end run
"#;
                if let Ok(out) = Command::new("/usr/bin/osascript")
                    .args(["-e", script, target_app, proc_name, proj])
                    .output()
                {
                    if out.status.success() {
                        focused_specific = true;
                    }
                }
            }
            if !focused_specific {
                let status = Command::new("/usr/bin/open")
                    .args(["-a", target_app])
                    .status()
                    .map_err(|e| format!("无法唤起 {target_app}：{e}"))?;
                if !status.success() {
                    return Err(format!("未能打开或切换到 {target_app}"));
                }
            }
        }
        #[cfg(target_os = "windows")]
        {
            let needle = project.as_deref().unwrap_or(target_app);
            let _ = new_hidden_command("powershell.exe")
                .env("LAMBY_TARGET_APP", needle)
                .env("LAMBY_FALLBACK_APP", target_app)
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    "$w = New-Object -ComObject WScript.Shell; if (-not $w.AppActivate($env:LAMBY_TARGET_APP)) { [void]$w.AppActivate($env:LAMBY_FALLBACK_APP) }",
                ])
                .status();
        }
    }
    Ok(())
}

// 2026-12-14：支持 Herdr 终端聚焦与非 Herdr 来源终端/IDE 窗口唤起（2026-12-15 支持 cwd 项目窗口精准匹配）。
#[tauri::command]
fn focus_external_alert(
    app: tauri::AppHandle,
    alerts: State<'_, ExternalAlerts>,
    cfg: State<'_, IntegrationState>,
    id: String,
    terminal_id: Option<String>,
    app_name: Option<String>,
    cwd: Option<String>,
) -> Result<Vec<ExternalAlert>, String> {
    focus_target_window(&cfg, terminal_id, app_name, cwd)?;
    dismiss_external_alert(app, alerts, id)
}

// 2026-12-15：多 Agent「进行中」微看板点击某条进行中任务时，直接跳往对应项目窗口/终端。
#[tauri::command]
fn focus_working_agent(
    cfg: State<'_, IntegrationState>,
    terminal_id: Option<String>,
    app_name: Option<String>,
    cwd: Option<String>,
) -> Result<(), String> {
    focus_target_window(&cfg, terminal_id, app_name, cwd)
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
        "claude" => {
            let settings_path = PathBuf::from(&status.claude_settings_path);
            if connect {
                integrations::connect_claude(&settings_path, &script)?;
            } else {
                integrations::disconnect_claude(&settings_path)?;
            }
        }
        "cursor" => {
            let hooks_path = PathBuf::from(&status.cursor_hooks_path);
            if connect {
                integrations::connect_cursor(&hooks_path, &script)?;
            } else {
                integrations::disconnect_cursor(&hooks_path)?;
            }
        }
        "opencode" => {
            let plugin_path = PathBuf::from(&status.opencode_plugin_path);
            if connect {
                integrations::connect_opencode(&plugin_path, &script)?;
            } else {
                integrations::disconnect_opencode(&plugin_path)?;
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
        app_name: None,
        cwd: None,
        duration_secs: Some(42),
        created_at: Local::now().to_rfc3339(),
    };
    push_and_notify(&app, alert, true)
}

#[tauri::command]
fn get_dock_edge(app: tauri::AppHandle) -> Option<String> {
    app.get_webview_window("main")
        .and_then(|w| window::sync_and_get_dock_edge(&w).map(str::to_string))
}

#[tauri::command]
fn set_layout(app: tauri::AppHandle, width: f64, height: f64) -> Result<(), String> {
    if !width.is_finite()
        || !height.is_finite()
        || !(24.0..=600.0).contains(&width)
        || !(24.0..=900.0).contains(&height)
    {
        return Err("窗口尺寸无效".into());
    }
    let w = app.get_webview_window("main").ok_or("窗口不可用")?;
    window::fit_window(&w, width, height)?;
    if !window::OVERLAY_ACTIVE.load(Ordering::SeqCst) {
        w.show().map_err(error)?;
    }
    Ok(())
}

fn tray_action(app: &tauri::AppHandle, name: &str) {
    match name {
        "show" => window::show(app),
        "hide" => {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.hide();
            }
        }
        "settings" => {
            window::show(app);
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
                "quick_focus" => {
                    window::show(app);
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
                    let paused = !s.hydration.paused;
                    Action::PauseReminders { paused }
                }
            };
            match s.dispatch(action, now).and_then(|_| s.snapshot(now)) {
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

fn handle_hotkey(app: &tauri::AppHandle, action: crate::hotkeys::HotkeyAction) {
    match action {
        crate::hotkeys::HotkeyAction::TogglePanel => {
            if window::OVERLAY_ACTIVE.load(Ordering::SeqCst) {
                return;
            }
            if let Some(w) = app.get_webview_window("main") {
                if !w.is_visible().unwrap_or(false) {
                    window::show(app);
                    let _ = app.emit("hotkey-action", "open-panel");
                } else {
                    let _ = w.set_ignore_cursor_events(false);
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
                    window::show(app);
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

// 2026-12-15：统一处理 CLI (--cmd) 与 lamby:// 深链控制指令，方便 Raycast / Alfred / Shell 一行联动。
pub(super) fn handle_control_command(app: &tauri::AppHandle, cmd: &str) {
    match cmd {
        "toggle" => handle_hotkey(app, crate::hotkeys::HotkeyAction::TogglePanel),
        "focus-toggle" => handle_hotkey(app, crate::hotkeys::HotkeyAction::ToggleQuickFocus),
        "dnd-toggle" => handle_hotkey(app, crate::hotkeys::HotkeyAction::ToggleDnd),
        "focus-start" | "focus-pause" | "dnd-1h" | "dnd-off" => {
            let state = app.state::<Backend>();
            let now = Local::now();
            let mut s = match state.0.lock() {
                Ok(s) => s,
                Err(_) => return,
            };
            let op = match cmd {
                "focus-start" => {
                    window::show(app);
                    if s.focus.as_ref().is_some_and(|f| f.phase == "paused") {
                        Action::ResumeFocus
                    } else if s.focus.as_ref().is_some_and(|f| f.phase == "running") {
                        return;
                    } else {
                        Action::StartQuickFocus {
                            minutes: None,
                            title: None,
                        }
                    }
                }
                "focus-pause" => Action::PauseFocus,
                "dnd-1h" => Action::SetDnd { mode: "1h".into() },
                _ => Action::SetDnd { mode: "off".into() },
            };
            if let Ok(v) = s.dispatch(op, now).and_then(|_| s.snapshot(now)) {
                drop(s);
                let _ = app.emit("snapshot", &v);
                sync_tray_title(app);
            }
        }
        _ => {}
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            let mut handled_url = false;
            for arg in args.iter().skip(1) {
                if let Some(act) = integrations::parse_lamby_url(arg) {
                    handled_url = true;
                    match act {
                        integrations::LambyUrlAction::Command(cmd) => {
                            handle_control_command(app, &cmd);
                        }
                        integrations::LambyUrlAction::Notify {
                            source,
                            status,
                            title,
                            body,
                        } => {
                            let alert = ExternalAlert {
                                id: uuid::Uuid::new_v4().to_string(),
                                source,
                                status,
                                title,
                                body,
                                context: "lamby://".into(),
                                terminal_id: None,
                                app_name: None,
                                cwd: None,
                                duration_secs: None,
                                created_at: Local::now().to_rfc3339(),
                            };
                            let _ = push_and_notify(app, alert, true);
                        }
                    }
                }
            }
            if !handled_url {
                window::show(app);
            }
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            speak,
            get_snapshot,
            dispatch,
            set_layout,
            set_hit_regions,
            get_dock_edge,
            get_diagnostics,
            list_custom_skins,
            open_skins_folder,
            import_skin_zip,
            create_skin_template,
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
            focus_working_agent,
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
            app.manage(AgentActivityState(Mutex::new(
                AgentActivityTracker::default(),
            )));
            app.manage(IntegrationState(Mutex::new(integration_cfg)));
            app.manage(DoneDeduperState(Mutex::new(
                integrations::DoneDeduper::default(),
            )));
            app.manage(HitRegionsState(Mutex::new(HitRegionTracker::default())));
            app.manage(DiagnosticsState(Mutex::new(DiagnosticsData::default())));
            if let Some(w) = app.get_webview_window("main") {
                w.set_always_on_top(top)?;
                let _ = w.set_visible_on_all_workspaces(true);
                let saved = std::fs::read_to_string(path.join("window.json"))
                    .ok()
                    .and_then(|v| serde_json::from_str::<SavedWindow>(&v).ok())
                    .map(|p| (p.x, p.y, p.width));
                window::restore_window_position(&w, saved).map_err(std::io::Error::other)?;
                window::fit_window(&w, 148.0, 126.0).map_err(std::io::Error::other)?;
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
                        window::show(tray.app_handle());
                    }
                })
                .build(app)?;
            let handle = app.handle().clone();
            crate::keyboard::start_if_allowed(&handle);
            let hk_handle = app.handle().clone();
            crate::hotkeys::start(&handle, move |act| handle_hotkey(&hk_handle, act));
            watcher::start_notification_listener(&handle, path);
            watcher::start_herdr_poller(&handle);
            watcher::start_tick_watcher(&handle);
            watcher::start_click_through_watcher(&handle);
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                if window.label() == "main" {
                    let _ = window.hide();
                }
            }
            // 2026-12-14：仅在缩放/分辨率变更时触发 fit_window，移除后台 15s 定时唤醒。
            WindowEvent::ScaleFactorChanged { .. } => {
                if window.label() == "main" {
                    if let Some(w) = window.app_handle().get_webview_window("main") {
                        if let (Ok(size), Ok(scale)) = (w.inner_size(), w.scale_factor()) {
                            let _ = window::fit_window(
                                &w,
                                size.width as f64 / scale,
                                size.height as f64 / scale,
                            );
                        }
                    }
                }
            }
            WindowEvent::Moved(position) => {
                if window.label() == "main" {
                    if let Some(w) = window.app_handle().get_webview_window("main") {
                        window::on_main_window_moved(window.app_handle(), &w);
                    }
                    if !window::is_fitting_window() {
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
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("羊小隅启动失败，请检查本机应用数据目录是否可写");
}
