// 2026-12-15：新增 Cursor / OpenCode 一键接入、只读 Session 兜底（passive.rs）、WorkingAgent 微看板数据、cwd 精准跳窗与 lamby:// 指令解析。
// 2026-12-14：拆分 hooks / herdr / notify_script.py 子模块；支持外部提醒来源应用推断（appName）与单次耗时（durationSecs）。
// 2026-12-01：外部任务提醒的统一入口——跨电脑动态探测路径、无损接入 Codex/Gemini/Claude 钩子、解析 Herdr 状态并生成可移植通知脚本。
mod herdr;
mod hooks;
mod passive;

pub use herdr::*;
pub use hooks::*;
pub use passive::*;

use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const MAX_ALERTS: usize = 20;

const NOTIFY_SCRIPT: &str = include_str!("integrations/notify_script.py");

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationConfig {
    pub enabled: bool,
    pub herdr_watch: bool,
    pub custom_herdr_bin: String,
    pub custom_codex_config: String,
    pub custom_gemini_hooks: String,
    // 2026-12-03：支持 Claude Code settings.json 自定义路径覆盖。
    #[serde(default)]
    pub custom_claude_settings: String,
    // 2026-12-15：支持 Cursor hooks.json、OpenCode 插件自定义路径与零配置只读 Session 活跃兜底开关。
    #[serde(default)]
    pub custom_cursor_hooks: String,
    #[serde(default)]
    pub custom_opencode_plugin: String,
    #[serde(default)]
    pub passive_session_watch: bool,
}

impl Default for IntegrationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            herdr_watch: true,
            custom_herdr_bin: String::new(),
            custom_codex_config: String::new(),
            custom_gemini_hooks: String::new(),
            custom_claude_settings: String::new(),
            custom_cursor_hooks: String::new(),
            custom_opencode_plugin: String::new(),
            passive_session_watch: false,
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExternalAlert {
    pub id: String,
    pub source: String,
    pub status: String,
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub context: String,
    pub terminal_id: Option<String>,
    // 2026-12-14：来源桌面应用名（用于非 Herdr 气泡一键唤起终端/IDE）与任务耗时秒数。
    #[serde(default)]
    pub app_name: Option<String>,
    // 2026-12-15：项目工作目录（用于 VS Code/Cursor 按项目名精准聚焦目标窗口）。
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub duration_secs: Option<u64>,
    pub created_at: String,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationStatus {
    pub config: IntegrationConfig,
    pub notify_script: String,
    pub herdr_bin: Option<String>,
    pub herdr_running: bool,
    pub codex_config_path: String,
    pub codex_detected: bool,
    pub codex_connected: bool,
    pub gemini_hooks_path: String,
    pub gemini_detected: bool,
    pub gemini_connected: bool,
    // 2026-12-03：Claude Code 探测路径与一键接入状态。
    pub claude_settings_path: String,
    pub claude_detected: bool,
    pub claude_connected: bool,
    // 2026-12-15：Cursor 与 OpenCode 探测路径与一键接入状态。
    pub cursor_hooks_path: String,
    pub cursor_detected: bool,
    pub cursor_connected: bool,
    pub opencode_plugin_path: String,
    pub opencode_detected: bool,
    pub opencode_connected: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HerdrAgentState {
    pub terminal: String,
    pub app: String,
    pub status: String,
    pub space_name: String,
    pub tab_name: String,
    pub name: Option<String>,
}

// 2026-12-15：单条运行中 Agent 摘要，供多 Agent「进行中」微看板与精准跳窗使用。
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkingAgent {
    pub id: String,
    pub source: String,
    pub app: String,
    pub project: String,
    pub title: String,
    pub started_at_ms: u64,
    pub terminal_id: Option<String>,
    pub app_name: Option<String>,
    pub cwd: Option<String>,
}

// 2026-12-03：统一实时 Agent 运行中状态摘要，驱动小羊身旁的鼠尾草绿呼吸指示点（2026-12-15 扩展明细列表）。
#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentActivity {
    pub working_count: usize,
    pub working_apps: Vec<String>,
    #[serde(default)]
    pub working_items: Vec<WorkingAgent>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct IncomingPayload {
    pub source: Option<String>,
    pub status: Option<String>,
    pub title: Option<String>,
    pub body: Option<String>,
    #[serde(default)]
    pub context: Option<String>,
    pub terminal_id: Option<String>,
    #[serde(default)]
    pub app_name: Option<String>,
    #[serde(default)]
    pub cwd: Option<String>,
}

pub fn config_file_path(app_dir: &Path) -> PathBuf {
    app_dir.join("integrations.json")
}

pub fn notify_script_path(app_dir: &Path) -> PathBuf {
    app_dir.join("bin").join("lamby-notify")
}

pub fn notify_cmd_path(app_dir: &Path) -> PathBuf {
    app_dir.join("bin").join("lamby-notify.cmd")
}

pub fn socket_path(app_dir: &Path) -> PathBuf {
    app_dir.join("notify.sock")
}

// 2026-12-01：Windows 本地回环 TCP 端口与校验令牌文件。
pub fn endpoint_file_path(app_dir: &Path) -> PathBuf {
    app_dir.join("notify-endpoint.json")
}

pub fn prev_codex_notify_path(app_dir: &Path) -> PathBuf {
    app_dir.join("codex-prev-notify.json")
}

pub fn load_config(app_dir: &Path) -> IntegrationConfig {
    let path = config_file_path(app_dir);
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<IntegrationConfig>(&text).ok())
        .unwrap_or_default()
}

pub fn save_config(app_dir: &Path, config: &IntegrationConfig) -> Result<(), String> {
    fs::create_dir_all(app_dir).map_err(|e| format!("无法创建配置目录：{e}"))?;
    let sanitized = IntegrationConfig {
        enabled: config.enabled,
        herdr_watch: config.herdr_watch,
        custom_herdr_bin: config.custom_herdr_bin.trim().to_string(),
        custom_codex_config: config.custom_codex_config.trim().to_string(),
        custom_gemini_hooks: config.custom_gemini_hooks.trim().to_string(),
        custom_claude_settings: config.custom_claude_settings.trim().to_string(),
        custom_cursor_hooks: config.custom_cursor_hooks.trim().to_string(),
        custom_opencode_plugin: config.custom_opencode_plugin.trim().to_string(),
        passive_session_watch: config.passive_session_watch,
    };
    let text = serde_json::to_string_pretty(&sanitized)
        .map_err(|e| format!("序列化集成配置失败：{e}"))?;
    fs::write(config_file_path(app_dir), format!("{text}\n"))
        .map_err(|e| format!("保存集成配置失败：{e}"))
}

// 2026-12-01：跨平台用户主目录探测（macOS/Linux 优先 HOME，Windows 兼容 USERPROFILE）。
pub fn user_home_dir() -> Option<PathBuf> {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

pub(crate) fn expand_tilde(raw: &str, home: Option<&Path>) -> PathBuf {
    let trimmed = raw.trim();
    if let Some(h) = home {
        if trimmed == "~" {
            return h.to_path_buf();
        }
        if let Some(rest) = trimmed
            .strip_prefix("~/")
            .or_else(|| trimmed.strip_prefix("~\\"))
        {
            return h.join(rest);
        }
    }
    PathBuf::from(trimmed)
}

fn exe_names(base: &str) -> Vec<String> {
    if cfg!(target_os = "windows") && !base.ends_with(".exe") {
        vec![format!("{base}.exe"), format!("{base}.cmd"), base.to_string()]
    } else {
        vec![base.to_string()]
    }
}

pub(crate) fn find_executable(
    name: &str,
    extra_candidates: &[PathBuf],
    path_env: Option<&str>,
) -> Option<PathBuf> {
    let names = exe_names(name);
    if let Some(paths) = path_env {
        for dir in env::split_paths(paths) {
            for item in &names {
                let candidate = dir.join(item);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    for candidate in extra_candidates {
        if candidate.is_file() {
            return Some(candidate.clone());
        }
    }
    None
}

// 2026-12-01：跨电脑动态探测 herdr-app，优先用户自定义路径，其次 PATH 和常见安装目录（兼容 Windows）。
pub fn detect_herdr_bin(
    custom: &str,
    home: Option<&Path>,
    path_env: Option<&str>,
) -> Option<PathBuf> {
    let trimmed = custom.trim();
    if !trimmed.is_empty() {
        let p = expand_tilde(trimmed, home);
        return if p.is_file() { Some(p) } else { None };
    }
    let mut candidates = vec![
        PathBuf::from("/opt/homebrew/bin/herdr-app"),
        PathBuf::from("/usr/local/bin/herdr-app"),
        PathBuf::from("/Applications/Herdr.app/Contents/MacOS/herdr-app"),
    ];
    if let Some(local_app) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        candidates.push(local_app.join("Programs").join("Herdr").join("herdr-app.exe"));
    }
    if let Some(h) = home {
        candidates.insert(0, h.join(".local/bin/herdr-app.exe"));
        candidates.insert(1, h.join(".local/bin/herdr-app"));
        candidates.push(h.join(".cargo/bin/herdr-app.exe"));
        candidates.push(h.join(".cargo/bin/herdr-app"));
        candidates.push(h.join("Applications/Herdr.app/Contents/MacOS/herdr-app"));
    }
    find_executable("herdr-app", &candidates, path_env)
}

pub fn herdr_socket_path(home: Option<&Path>, herdr_app_home: Option<&str>) -> Option<PathBuf> {
    if let Some(dir) = herdr_app_home.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(expand_tilde(dir, home).join("herdr-app.sock"));
    }
    home.map(|h| h.join(".config/herdr-app/herdr-app.sock"))
}

pub fn ensure_notify_script(app_dir: &Path) -> Result<PathBuf, String> {
    let path = notify_script_path(app_dir);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建通知脚本目录：{e}"))?;
    }
    let changed = fs::read_to_string(&path).ok().as_deref() != Some(NOTIFY_SCRIPT);
    if changed {
        fs::write(&path, NOTIFY_SCRIPT).map_err(|e| format!("写入通知脚本失败：{e}"))?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(0o755);
        fs::set_permissions(&path, perms).map_err(|e| format!("设置脚本执行权限失败：{e}"))?;
        Ok(path)
    }
    #[cfg(windows)]
    {
        // 2026-12-01：Windows 生成 .cmd 包装脚本，方便 Hook 与终端命令直接调用。
        let cmd_path = notify_cmd_path(app_dir);
        let cmd_body = "@echo off\r\npython \"%~dp0lamby-notify\" %*\r\n";
        if fs::read_to_string(&cmd_path).ok().as_deref() != Some(cmd_body) {
            fs::write(&cmd_path, cmd_body).map_err(|e| format!("写入通知批处理失败：{e}"))?;
        }
        Ok(cmd_path)
    }
    #[cfg(not(any(unix, windows)))]
    Ok(path)
}

pub fn inspect_status(app_dir: &Path, config: &IntegrationConfig) -> IntegrationStatus {
    let home = user_home_dir();
    let path_env = env::var("PATH").ok();
    let herdr_app_home = env::var("HERDR_APP_HOME").ok();
    let codex_home = env::var("CODEX_HOME").ok();
    let gemini_dir = env::var("GEMINI_CONFIG_DIR").ok();
    let claude_dir = env::var("CLAUDE_CONFIG_DIR").ok();

    let herdr_bin = detect_herdr_bin(
        &config.custom_herdr_bin,
        home.as_deref(),
        path_env.as_deref(),
    );
    let herdr_running = herdr_socket_path(home.as_deref(), herdr_app_home.as_deref())
        .is_some_and(|sock| sock.exists());

    let (codex_path, codex_detected) = detect_codex_config(
        &config.custom_codex_config,
        home.as_deref(),
        codex_home.as_deref(),
        path_env.as_deref(),
    );
    let codex_connected = fs::read_to_string(&codex_path)
        .ok()
        .is_some_and(|c| is_codex_connected(&c));

    let (gemini_path, gemini_detected) = detect_gemini_hooks(
        &config.custom_gemini_hooks,
        home.as_deref(),
        gemini_dir.as_deref(),
        path_env.as_deref(),
    );
    let gemini_connected = fs::read_to_string(&gemini_path)
        .ok()
        .is_some_and(|c| is_gemini_connected(&c));

    let (claude_path, claude_detected) = detect_claude_settings(
        &config.custom_claude_settings,
        home.as_deref(),
        claude_dir.as_deref(),
        path_env.as_deref(),
    );
    let claude_connected = fs::read_to_string(&claude_path)
        .ok()
        .is_some_and(|c| is_claude_connected(&c));

    let (cursor_path, cursor_detected) = detect_cursor_hooks(
        &config.custom_cursor_hooks,
        home.as_deref(),
        path_env.as_deref(),
    );
    let cursor_connected = fs::read_to_string(&cursor_path)
        .ok()
        .is_some_and(|c| is_cursor_connected(&c));

    let (opencode_path, opencode_detected) = detect_opencode_plugin(
        &config.custom_opencode_plugin,
        home.as_deref(),
        path_env.as_deref(),
    );
    let opencode_connected = fs::read_to_string(&opencode_path)
        .ok()
        .is_some_and(|c| is_opencode_connected(&c));

    IntegrationStatus {
        config: config.clone(),
        notify_script: notify_script_path(app_dir).to_string_lossy().to_string(),
        herdr_bin: herdr_bin.map(|p| p.to_string_lossy().to_string()),
        herdr_running,
        codex_config_path: codex_path.to_string_lossy().to_string(),
        codex_detected,
        codex_connected,
        gemini_hooks_path: gemini_path.to_string_lossy().to_string(),
        gemini_detected,
        gemini_connected,
        claude_settings_path: claude_path.to_string_lossy().to_string(),
        claude_detected,
        claude_connected,
        cursor_hooks_path: cursor_path.to_string_lossy().to_string(),
        cursor_detected,
        cursor_connected,
        opencode_plugin_path: opencode_path.to_string_lossy().to_string(),
        opencode_detected,
        opencode_connected,
    }
}

// 2026-12-01：Windows 回环 TCP 通知校验本地随机令牌，避免其他本机进程伪造气泡。
pub fn build_alert_from_tcp_line(
    line: &str,
    expected_token: &str,
) -> Result<ExternalAlert, String> {
    if line.len() > 8192 {
        return Err("通知内容过长".into());
    }
    let val: Value =
        serde_json::from_str(line).map_err(|e| format!("无效的通知载荷：{e}"))?;
    let token = val.get("token").and_then(|v| v.as_str()).unwrap_or("");
    if expected_token.is_empty() || token != expected_token {
        return Err("本地通知令牌不匹配".into());
    }
    build_alert_from_line(line)
}

pub fn build_alert_from_line(line: &str) -> Result<ExternalAlert, String> {
    if line.len() > 8192 {
        return Err("通知内容过长".into());
    }
    let payload: IncomingPayload =
        serde_json::from_str(line).map_err(|e| format!("无效的通知载荷：{e}"))?;
    let source = payload
        .source
        .unwrap_or_else(|| "cli".into())
        .trim()
        .to_string();
    let status = payload
        .status
        .unwrap_or_else(|| "done".into())
        .trim()
        .to_string();
    let title = payload
        .title
        .unwrap_or_else(|| "任务已完成".into())
        .trim()
        .to_string();
    let body = payload.body.unwrap_or_default().trim().to_string();
    let context = payload.context.unwrap_or_default().trim().to_string();
    let terminal_id = payload
        .terminal_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let app_name = payload
        .app_name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let cwd = payload
        .cwd
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Ok(ExternalAlert {
        id: Uuid::new_v4().to_string(),
        source: if source.is_empty() { "cli".into() } else { source },
        status: if status.is_empty() { "done".into() } else { status },
        title: if title.is_empty() { "任务已完成".into() } else { title },
        body,
        context,
        terminal_id,
        app_name,
        cwd,
        duration_secs: None,
        created_at: Local::now().to_rfc3339(),
    })
}

// 2026-12-15：解析通过 Socket 或 lamby:// 传来的轻量控制指令（focus-start / focus-pause / dnd-1h / dnd-off / toggle）。
pub fn parse_control_command(line: &str, expected_token: Option<&str>) -> Option<String> {
    if line.len() > 2048 {
        return None;
    }
    let val: Value = serde_json::from_str(line).ok()?;
    if let Some(expected) = expected_token {
        let token = val.get("token").and_then(|v| v.as_str()).unwrap_or("");
        if expected.is_empty() || token != expected {
            return None;
        }
    }
    let cmd = val.get("cmd")?.as_str()?.trim().to_ascii_lowercase();
    if matches!(
        cmd.as_str(),
        "focus-start" | "focus-pause" | "focus-toggle" | "dnd-1h" | "dnd-off" | "dnd-toggle" | "toggle"
    ) {
        Some(cmd)
    } else {
        None
    }
}

// 2026-12-15：解析 lamby:// 深链（支持 Raycast / Alfred / Shell 控制指令与通知）。
#[derive(Debug, PartialEq, Eq)]
pub enum LambyUrlAction {
    Command(String),
    Notify {
        source: String,
        status: String,
        title: String,
        body: String,
    },
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn parse_lamby_url(raw: &str) -> Option<LambyUrlAction> {
    let rest = raw.trim().strip_prefix("lamby://")?;
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let normalized = path.trim_matches('/').to_ascii_lowercase();
    match normalized.as_str() {
        "focus/start" | "focus-start" => Some(LambyUrlAction::Command("focus-start".into())),
        "focus/pause" | "focus-pause" => Some(LambyUrlAction::Command("focus-pause".into())),
        "focus/toggle" | "focus-toggle" => Some(LambyUrlAction::Command("focus-toggle".into())),
        "dnd/1h" | "dnd-1h" => Some(LambyUrlAction::Command("dnd-1h".into())),
        "dnd/off" | "dnd-off" => Some(LambyUrlAction::Command("dnd-off".into())),
        "dnd/toggle" | "dnd-toggle" => Some(LambyUrlAction::Command("dnd-toggle".into())),
        "toggle" => Some(LambyUrlAction::Command("toggle".into())),
        "notify" => {
            let mut source = "cli".to_string();
            let mut status = "done".to_string();
            let mut title = "任务已完成".to_string();
            let mut body = String::new();
            for pair in query.split('&') {
                if let Some((k, v)) = pair.split_once('=') {
                    let val = percent_decode(v).trim().to_string();
                    match k {
                        "source" if !val.is_empty() => source = val.chars().take(24).collect(),
                        "status" if !val.is_empty() => status = val.chars().take(16).collect(),
                        "title" if !val.is_empty() => title = val.chars().take(80).collect(),
                        "body" => body = val.chars().take(140).collect(),
                        _ => {}
                    }
                }
            }
            Some(LambyUrlAction::Notify {
                source,
                status,
                title,
                body,
            })
        }
        _ => None,
    }
}

// 2026-12-15：从工作目录提取用于精准窗口匹配的项目目录名。
pub fn project_label_from_cwd(cwd: &str) -> Option<String> {
    let t = cwd.trim();
    if t.is_empty() {
        return None;
    }
    Path::new(t)
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 80)
        .map(ToOwned::to_owned)
}

// 2026-12-14：仅允许安全字符构成的应用名称（防命令注入，用于非 Herdr 气泡唤起终端/IDE）。
pub fn is_safe_app_name(name: &str) -> bool {
    let t = name.trim();
    !t.is_empty()
        && t.len() <= 48
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, VecDeque};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!("lamby_integ_{tag}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn codex_multiline_notify_chains_prev_and_restores_losslessly() {
        let root = temp_dir("codex");
        let app_dir = root.join("app");
        let codex_cfg = root.join("codex/config.toml");
        fs::create_dir_all(codex_cfg.parent().unwrap()).unwrap();
        let original = concat!(
            "# 用户注释\n",
            "notify = [\n",
            "    \"/Applications/Sky.app/Contents/MacOS/Sky\",\n",
            "    \"turn-ended\",\n",
            "]\n",
            "service_tier = \"fast\"\n",
            "\n",
            "[profiles.work]\n",
            "model = \"gpt-5\"\n"
        );
        fs::write(&codex_cfg, original).unwrap();
        let script = ensure_notify_script(&app_dir).unwrap();

        connect_codex(&codex_cfg, &app_dir, &script).unwrap();
        let connected_text = fs::read_to_string(&codex_cfg).unwrap();
        assert!(is_codex_connected(&connected_text));
        assert!(connected_text.contains("# 用户注释"));
        assert!(connected_text.contains("service_tier = \"fast\""));
        assert!(connected_text.contains("[profiles.work]"));
        assert!(connected_text.contains("--chain-codex"));
        let prev: Vec<String> =
            serde_json::from_str(&fs::read_to_string(prev_codex_notify_path(&app_dir)).unwrap())
                .unwrap();
        assert_eq!(
            prev,
            vec![
                "/Applications/Sky.app/Contents/MacOS/Sky".to_string(),
                "turn-ended".to_string()
            ]
        );

        disconnect_codex(&codex_cfg, &app_dir).unwrap();
        let restored = fs::read_to_string(&codex_cfg).unwrap();
        assert!(!is_codex_connected(&restored));
        assert_eq!(restored, original);
    }

    #[test]
    fn codex_without_notify_inserts_and_cleans_up() {
        let root = temp_dir("codex_empty");
        let app_dir = root.join("app");
        let codex_cfg = root.join("config.toml");
        let original = "model = \"o3\"\n";
        fs::write(&codex_cfg, original).unwrap();
        let script = ensure_notify_script(&app_dir).unwrap();

        connect_codex(&codex_cfg, &app_dir, &script).unwrap();
        let connected = fs::read_to_string(&codex_cfg).unwrap();
        assert!(is_codex_connected(&connected));
        assert!(connected.contains(original));

        disconnect_codex(&codex_cfg, &app_dir).unwrap();
        assert_eq!(fs::read_to_string(&codex_cfg).unwrap(), original);
    }

    #[test]
    fn gemini_hooks_preserves_other_hooks_and_quotes_spaces() {
        let root = temp_dir("gemini spaces");
        let hooks = root.join("hooks.json");
        let script = root.join("Application Support/lamby-notify");
        fs::write(
            &hooks,
            r#"{"other-hook":{"Stop":[{"type":"command","command":"echo ok"}]}}"#,
        )
        .unwrap();

        connect_gemini(&hooks, &script).unwrap();
        let text = fs::read_to_string(&hooks).unwrap();
        assert!(is_gemini_connected(&text));
        assert!(text.contains("other-hook"));
        let val: Value = serde_json::from_str(&text).unwrap();
        let cmd = val["lamby-notify"]["Stop"][0]["command"]
            .as_str()
            .unwrap();
        assert!(cmd.starts_with('\''));
        assert!(cmd.contains("Application Support/lamby-notify'"));

        disconnect_gemini(&hooks).unwrap();
        let after = fs::read_to_string(&hooks).unwrap();
        assert!(!is_gemini_connected(&after));
        assert!(after.contains("other-hook"));
    }

    #[test]
    fn herdr_ls_diff_skips_baseline_and_fires_on_done_and_blocked() {
        let json1 = r#"{
          "spaces": [{
            "name": "Lamby",
            "tabs": [{
              "name": "build",
              "terminals": [
                {"terminal": "t1", "app": "codex", "status": "working", "name": null},
                {"terminal": "t2", "app": "antigravity", "status": "done", "name": null}
              ]
            }]
          }]
        }"#;
        let json2 = r#"{
          "spaces": [{
            "name": "Lamby",
            "tabs": [{
              "name": "build",
              "terminals": [
                {"terminal": "t1", "app": "codex", "status": "done", "name": null},
                {"terminal": "t2", "app": "antigravity", "status": "blocked", "name": null}
              ]
            }]
          }]
        }"#;
        let mut prev = HashMap::new();
        let mut init = false;
        let s1 = parse_herdr_ls(json1).unwrap();
        assert!(diff_herdr_states(&mut prev, &mut init, &s1, "2026-12-01T14:00:00+08:00").is_empty());

        let s2 = parse_herdr_ls(json2).unwrap();
        let alerts = diff_herdr_states(&mut prev, &mut init, &s2, "2026-12-01T14:00:02+08:00");
        assert_eq!(alerts.len(), 2);
        assert_eq!(alerts[0].title, "Codex 任务已完成");
        assert_eq!(alerts[0].terminal_id.as_deref(), Some("t1"));
        assert_eq!(alerts[1].title, "Gemini 等待你确认");
        assert_eq!(alerts[1].status, "blocked");
        assert!(diff_herdr_states(&mut prev, &mut init, &s2, "2026-12-01T14:00:04+08:00").is_empty());
    }

    #[test]
    fn custom_paths_override_defaults() {
        let root = temp_dir("paths");
        let custom_herdr = root.join("my-herdr");
        fs::write(&custom_herdr, "#!/bin/sh\n").unwrap();
        assert_eq!(
            detect_herdr_bin(&custom_herdr.to_string_lossy(), Some(&root), None),
            Some(custom_herdr)
        );
        let (codex, _) = detect_codex_config(
            "~/custom-codex/config.toml",
            Some(&root),
            Some("/ignored"),
            None,
        );
        assert_eq!(codex, root.join("custom-codex/config.toml"));
        let (gemini, _) = detect_gemini_hooks(
            "~/custom-gemini/hooks.json",
            Some(&root),
            Some("/ignored"),
            None,
        );
        assert_eq!(gemini, root.join("custom-gemini/hooks.json"));
    }

    #[test]
    fn herdr_blocked_auto_dismisses_but_done_persists() {
        let mut q = VecDeque::new();
        q.push_back(ExternalAlert {
            id: "h1".into(),
            source: "herdr".into(),
            status: "blocked".into(),
            title: "Gemini 等待你确认".into(),
            body: "请确认命令".into(),
            context: "Workspace · t1".into(),
            terminal_id: Some("t1".into()),
            app_name: Some("Herdr".into()),
            cwd: None,
                duration_secs: None,
            created_at: "2026-12-01T14:00:00+08:00".into(),
        });
        q.push_back(ExternalAlert {
            id: "h1-closed".into(),
            source: "herdr".into(),
            status: "blocked".into(),
            title: "已关闭阻塞".into(),
            body: "".into(),
            context: "t9".into(),
            terminal_id: Some("t9".into()),
            app_name: Some("Herdr".into()),
            cwd: None,
                duration_secs: None,
            created_at: "2026-12-01T14:00:00+08:00".into(),
        });
        q.push_back(ExternalAlert {
            id: "h2".into(),
            source: "herdr".into(),
            status: "done".into(),
            title: "Codex 任务已完成".into(),
            body: "修复权限异常".into(),
            context: "Lamby · t2".into(),
            terminal_id: Some("t2".into()),
            app_name: Some("Herdr".into()),
            cwd: None,
                duration_secs: None,
            created_at: "2026-12-01T14:00:00+08:00".into(),
        });
        q.push_back(ExternalAlert {
            id: "h3".into(),
            source: "herdr".into(),
            status: "done".into(),
            title: "已关闭终端的完成提醒".into(),
            body: "".into(),
            context: "t3".into(),
            terminal_id: Some("t3".into()),
            app_name: Some("Herdr".into()),
            cwd: None,
                duration_secs: None,
            created_at: "2026-12-01T14:00:00+08:00".into(),
        });
        q.push_back(ExternalAlert {
            id: "c1".into(),
            source: "codex".into(),
            status: "done".into(),
            title: "独立 Codex".into(),
            body: "".into(),
            context: "".into(),
            terminal_id: None,
            app_name: None,
            cwd: None,
                duration_secs: None,
            created_at: "2026-12-01T14:00:00+08:00".into(),
        });

        let current = vec![
            HerdrAgentState {
                terminal: "t1".into(),
                app: "antigravity".into(),
                status: "working".into(),
                space_name: "Workspace".into(),
                tab_name: "1".into(),
                name: None,
            },
            HerdrAgentState {
                terminal: "t2".into(),
                app: "codex".into(),
                status: "done".into(),
                space_name: "Lamby".into(),
                tab_name: "1".into(),
                name: None,
            },
        ];
        assert!(reconcile_herdr_alerts(&mut q, &current));
        let ids: Vec<&str> = q.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, vec!["h2", "h3", "c1"]);

        let after_view = vec![HerdrAgentState {
            terminal: "t2".into(),
            app: "codex".into(),
            status: "idle".into(),
            space_name: "Lamby".into(),
            tab_name: "1".into(),
            name: None,
        }];
        assert!(!reconcile_herdr_alerts(&mut q, &after_view));
    }

    #[test]
    fn push_alert_replaces_stale_same_terminal_and_source() {
        let mut q = VecDeque::new();
        push_alert(
            &mut q,
            ExternalAlert {
                id: "1".into(),
                source: "herdr".into(),
                status: "blocked".into(),
                title: "旧阻塞".into(),
                body: "".into(),
                context: "".into(),
                terminal_id: Some("t1".into()),
                app_name: Some("Herdr".into()),
                cwd: None,
                duration_secs: None,
                created_at: "t0".into(),
            },
        );
        push_alert(
            &mut q,
            ExternalAlert {
                id: "2".into(),
                source: "herdr".into(),
                status: "done".into(),
                title: "新完成".into(),
                body: "".into(),
                context: "".into(),
                terminal_id: Some("t1".into()),
                app_name: Some("Herdr".into()),
                cwd: None,
                duration_secs: None,
                created_at: "t1".into(),
            },
        );
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].id, "2");

        push_alert(
            &mut q,
            ExternalAlert {
                id: "3".into(),
                source: "codex".into(),
                status: "done".into(),
                title: "Codex 1".into(),
                body: "".into(),
                context: "".into(),
                terminal_id: None,
                app_name: None,
                cwd: None,
                duration_secs: None,
                created_at: "t2".into(),
            },
        );
        push_alert(
            &mut q,
            ExternalAlert {
                id: "4".into(),
                source: "codex".into(),
                status: "done".into(),
                title: "Codex 2".into(),
                body: "".into(),
                context: "".into(),
                terminal_id: None,
                app_name: None,
                cwd: None,
                duration_secs: None,
                created_at: "t3".into(),
            },
        );
        assert_eq!(q.len(), 2);
        assert_eq!(q[0].id, "4");
        assert_eq!(q[1].id, "2");
    }

    #[test]
    fn diff_herdr_states_fires_on_focused_working_to_idle_only() {
        let mut prev = HashMap::new();
        let mut init = false;
        let baseline = vec![
            HerdrAgentState {
                terminal: "t1".into(),
                app: "antigravity".into(),
                status: "working".into(),
                space_name: "Lamby".into(),
                tab_name: "1".into(),
                name: None,
            },
            HerdrAgentState {
                terminal: "t2".into(),
                app: "codex".into(),
                status: "done".into(),
                space_name: "Lamby".into(),
                tab_name: "1".into(),
                name: None,
            },
            HerdrAgentState {
                terminal: "t3".into(),
                app: "claude".into(),
                status: "blocked".into(),
                space_name: "Lamby".into(),
                tab_name: "1".into(),
                name: None,
            },
        ];
        assert!(diff_herdr_states(&mut prev, &mut init, &baseline, "t0").is_empty());

        let next = vec![
            HerdrAgentState {
                terminal: "t1".into(),
                app: "antigravity".into(),
                status: "idle".into(),
                space_name: "Lamby".into(),
                tab_name: "1".into(),
                name: None,
            },
            HerdrAgentState {
                terminal: "t2".into(),
                app: "codex".into(),
                status: "idle".into(),
                space_name: "Lamby".into(),
                tab_name: "1".into(),
                name: None,
            },
            HerdrAgentState {
                terminal: "t3".into(),
                app: "claude".into(),
                status: "idle".into(),
                space_name: "Lamby".into(),
                tab_name: "1".into(),
                name: None,
            },
            HerdrAgentState {
                terminal: "t4".into(),
                app: "codex".into(),
                status: "idle".into(),
                space_name: "Lamby".into(),
                tab_name: "1".into(),
                name: None,
            },
        ];
        let alerts = diff_herdr_states(&mut prev, &mut init, &next, "t1");
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].terminal_id.as_deref(), Some("t1"));
        assert_eq!(alerts[0].status, "done");
        assert_eq!(alerts[0].title, "Gemini 任务已完成");
    }

    #[test]
    fn done_deduper_handles_hook_and_herdr_orders() {
        let mut d = DoneDeduper::default();
        assert!(!d.record_hook_done("t1", 1_000));
        assert!(!d.should_emit_herdr_done("t1", 3_000));
        assert!(d.should_emit_herdr_done("t2", 2_000));
        assert!(d.record_hook_done("t2", 3_500));
        assert!(!d.record_hook_done("t2", 20_000));
        assert!(d.should_emit_herdr_done("t1", 20_000));
    }

    #[test]
    fn context_and_hc_enrichment_strip_numeric_tabs_and_tui_chrome() {
        let home = Path::new("/Users/demo");
        assert_eq!(
            format_herdr_context("Workspace", "1", Some("/Users/demo"), Some(home), Some("t6")),
            "Workspace · t6"
        );
        assert_eq!(
            format_herdr_context(
                "Workspace",
                "1",
                Some("/Users/demo/work/demo-web-app"),
                Some(home),
                Some("t3")
            ),
            "demo-web-app · t3"
        );
        assert_eq!(
            format_herdr_context(
                "Lamby",
                "build",
                Some("/Users/demo/projects/Lamby"),
                Some(home),
                Some("t1")
            ),
            "Lamby · build · t1"
        );

        let hc_json = r#"{"title":"修复列表筛选状态异常 | demo-web-app...","cwd":"/Users/demo/work/Workspace","foreground":{"cwd":"/Users/demo/work/demo-web-app"}}"#;
        let (title, cwd) = parse_hc_get_meta(hc_json);
        assert_eq!(title, "修复列表筛选状态异常");
        assert_eq!(cwd.as_deref(), Some("/Users/demo/work/demo-web-app"));

        let screen = "\x1b[36m────────────────────────\x1b[0m\n│ Allow running `pnpm package` outside sandbox?\n│ 1. Yes\n│ 2. No\nesc to cancel · auto · Orchestrator\n❯\n";
        assert_eq!(
            extract_terminal_snippet(screen, "blocked"),
            "Allow running `pnpm package` outside sandbox?"
        );

        let mut alert = ExternalAlert {
            id: "a1".into(),
            source: "herdr".into(),
            status: "blocked".into(),
            title: "Gemini 等待你确认".into(),
            body: "".into(),
            context: "".into(),
            terminal_id: Some("t6".into()),
            app_name: Some("Herdr".into()),
            cwd: None,
                duration_secs: None,
            created_at: "t".into(),
        };
        let st = HerdrAgentState {
            terminal: "t6".into(),
            app: "antigravity".into(),
            status: "blocked".into(),
            space_name: "Workspace".into(),
            tab_name: "1".into(),
            name: None,
        };
        apply_herdr_enrichment(
            &mut alert,
            &st,
            &title,
            cwd.as_deref(),
            "Allow running `pnpm package` outside sandbox?",
            Some(home),
        );
        assert_eq!(alert.body, "Allow running `pnpm package` outside sandbox?");
        assert_eq!(alert.context, "demo-web-app · t6");
    }

    #[test]
    fn tcp_alert_requires_matching_local_token_and_reads_app_name() {
        let valid = r#"{"source":"gemini","status":"done","title":"Gemini 任务已完成","body":"已完成检查","context":"Lamby · t1","appName":"Ghostty","token":"secret-123"}"#;
        let alert = build_alert_from_tcp_line(valid, "secret-123").unwrap();
        assert_eq!(alert.source, "gemini");
        assert_eq!(alert.body, "已完成检查");
        assert_eq!(alert.context, "Lamby · t1");
        assert_eq!(alert.app_name.as_deref(), Some("Ghostty"));

        assert!(build_alert_from_tcp_line(valid, "wrong").is_err());
        let missing = r#"{"source":"gemini","status":"done","title":"无令牌"}"#;
        assert!(build_alert_from_tcp_line(missing, "secret-123").is_err());
    }

    // 2026-12-03：Claude Code settings.json 无损接入与断开，保留用户其余设置和其他 Hook，且重复接入幂等。
    // 2026-12-14：验证补挂 UserPromptSubmit（working 态）并在断开时全部无损清理。
    #[test]
    fn claude_settings_preserves_existing_hooks_and_disconnects_cleanly() {
        let dir = env::temp_dir().join(format!("lamby-claude-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let settings = dir.join("settings.json");
        let script = dir.join("Application Support").join("lamby-notify");
        fs::write(
            &settings,
            r#"{
  "model": "claude-sonnet-4",
  "hooks": {
    "Stop": [
      { "hooks": [{ "type": "command", "command": "/usr/local/bin/other-hook" }] }
    ]
  }
}
"#,
        )
        .unwrap();

        connect_claude(&settings, &script).unwrap();
        connect_claude(&settings, &script).unwrap();
        let connected = fs::read_to_string(&settings).unwrap();
        assert!(is_claude_connected(&connected));
        let parsed: Value = serde_json::from_str(&connected).unwrap();
        assert_eq!(parsed["model"], "claude-sonnet-4");
        assert_eq!(parsed["hooks"]["UserPromptSubmit"].as_array().unwrap().len(), 1);
        assert_eq!(parsed["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert_eq!(parsed["hooks"]["Notification"].as_array().unwrap().len(), 1);

        disconnect_claude(&settings).unwrap();
        let after = fs::read_to_string(&settings).unwrap();
        assert!(!is_claude_connected(&after));
        let parsed_after: Value = serde_json::from_str(&after).unwrap();
        assert_eq!(parsed_after["model"], "claude-sonnet-4");
        assert!(parsed_after["hooks"].get("UserPromptSubmit").is_none());
        assert_eq!(parsed_after["hooks"]["Stop"].as_array().unwrap().len(), 1);
        assert!(parsed_after["hooks"].get("Notification").is_none());
    }

    #[test]
    fn summarize_herdr_working_counts_and_deduplicates_apps() {
        let states = vec![
            HerdrAgentState {
                terminal: "t1".into(),
                app: "claude-code".into(),
                status: "working".into(),
                space_name: "Lamby".into(),
                tab_name: "1".into(),
                name: None,
            },
            HerdrAgentState {
                terminal: "t2".into(),
                app: "codex".into(),
                status: "working".into(),
                space_name: "Lamby".into(),
                tab_name: "2".into(),
                name: None,
            },
            HerdrAgentState {
                terminal: "t3".into(),
                app: "claude".into(),
                status: "working".into(),
                space_name: "Lamby".into(),
                tab_name: "3".into(),
                name: None,
            },
            HerdrAgentState {
                terminal: "t4".into(),
                app: "gemini".into(),
                status: "idle".into(),
                space_name: "Lamby".into(),
                tab_name: "4".into(),
                name: None,
            },
        ];
        let summary = summarize_herdr_working(&states);
        assert_eq!(summary.working_count, 3);
        assert_eq!(summary.working_apps, vec!["Claude", "Codex"]);
    }

    #[test]
    fn herdr_poll_backoff_scales_by_activity() {
        assert_eq!(next_herdr_poll_secs(false, true, true, 0), 8);
        assert_eq!(next_herdr_poll_secs(true, false, false, 0), 8);
        assert_eq!(next_herdr_poll_secs(true, true, true, 10), 2);
        assert_eq!(next_herdr_poll_secs(true, true, false, 0), 3);
        assert_eq!(next_herdr_poll_secs(true, true, false, 1), 3);
        assert_eq!(next_herdr_poll_secs(true, true, false, 2), 6);
        assert_eq!(next_herdr_poll_secs(true, true, false, 5), 8);
    }

    #[test]
    fn safe_app_name_filters_shell_metacharacters() {
        assert!(is_safe_app_name("Ghostty"));
        assert!(is_safe_app_name("Visual Studio Code"));
        assert!(!is_safe_app_name(""));
        assert!(!is_safe_app_name("Foo; rm -rf /"));
    }

    // 2026-12-15：验证 Cursor hooks.json 无损接入与断开，保留已有版本与其它钩子。
    #[test]
    fn cursor_hooks_preserve_existing_entries_and_disconnect_cleanly() {
        let dir = temp_dir("cursor");
        let hooks = dir.join("hooks.json");
        let script = dir.join("lamby-notify");
        fs::write(
            &hooks,
            r#"{
  "version": 1,
  "hooks": {
    "stop": [
      { "command": "/usr/local/bin/other-cursor-hook", "timeout": 5 }
    ]
  }
}"#,
        )
        .unwrap();

        connect_cursor(&hooks, &script).unwrap();
        connect_cursor(&hooks, &script).unwrap();
        let connected = fs::read_to_string(&hooks).unwrap();
        assert!(is_cursor_connected(&connected));
        let parsed: Value = serde_json::from_str(&connected).unwrap();
        assert_eq!(parsed["version"], 1);
        assert_eq!(parsed["hooks"]["beforeSubmitPrompt"].as_array().unwrap().len(), 1);
        assert_eq!(parsed["hooks"]["stop"].as_array().unwrap().len(), 2);

        disconnect_cursor(&hooks).unwrap();
        let after = fs::read_to_string(&hooks).unwrap();
        assert!(!is_cursor_connected(&after));
        let parsed_after: Value = serde_json::from_str(&after).unwrap();
        assert_eq!(parsed_after["hooks"]["stop"].as_array().unwrap().len(), 1);
        assert!(parsed_after["hooks"].get("beforeSubmitPrompt").is_none());
    }

    // 2026-12-15：验证 OpenCode 插件生成与按标记安全断开。
    #[test]
    fn opencode_plugin_connects_and_disconnects_by_marker() {
        let dir = temp_dir("opencode");
        let plugin = dir.join("plugins/lamby-notify.js");
        let script = dir.join("lamby-notify");
        connect_opencode(&plugin, &script).unwrap();
        let raw = fs::read_to_string(&plugin).unwrap();
        assert!(is_opencode_connected(&raw));
        assert!(raw.contains("permission.asked"));
        assert!(raw.contains("session.idle"));

        disconnect_opencode(&plugin).unwrap();
        assert!(!plugin.exists());
    }

    // 2026-12-15：验证 Socket 控制指令与 lamby:// 深链解析。
    #[test]
    fn control_commands_and_lamby_urls_parse_safely() {
        assert_eq!(
            parse_control_command(r#"{"cmd":"focus-start"}"#, None).as_deref(),
            Some("focus-start")
        );
        assert_eq!(
            parse_control_command(r#"{"cmd":"rm -rf"}"#, None),
            None
        );
        assert_eq!(
            parse_control_command(r#"{"cmd":"dnd-1h","token":"tok"}"#, Some("tok")).as_deref(),
            Some("dnd-1h")
        );
        assert_eq!(
            parse_control_command(r#"{"cmd":"dnd-1h","token":"bad"}"#, Some("tok")),
            None
        );

        assert_eq!(
            parse_lamby_url("lamby://focus/start"),
            Some(LambyUrlAction::Command("focus-start".into()))
        );
        assert_eq!(
            parse_lamby_url("lamby://dnd/1h"),
            Some(LambyUrlAction::Command("dnd-1h".into()))
        );
        assert_eq!(
            parse_lamby_url("lamby://notify?source=ci&title=Build%20OK&body=All+passed"),
            Some(LambyUrlAction::Notify {
                source: "ci".into(),
                status: "done".into(),
                title: "Build OK".into(),
                body: "All passed".into(),
            })
        );
        assert_eq!(parse_lamby_url("https://example.com"), None);
    }
}
