// 2026-12-01：外部任务提醒的统一入口——跨电脑动态探测路径、无损接入 Codex/Gemini 钩子、解析 Herdr 状态并生成可移植通知脚本。
use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, VecDeque};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const MAX_ALERTS: usize = 20;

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

// 2026-12-03：统一实时 Agent 运行中状态摘要，驱动小羊身旁的鼠尾草绿呼吸指示点。
#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentActivity {
    pub working_count: usize,
    pub working_apps: Vec<String>,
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

fn expand_tilde(raw: &str, home: Option<&Path>) -> PathBuf {
    let trimmed = raw.trim();
    if let Some(h) = home {
        if trimmed == "~" {
            return h.to_path_buf();
        }
        if let Some(rest) = trimmed.strip_prefix("~/").or_else(|| trimmed.strip_prefix("~\\")) {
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

fn find_executable(name: &str, extra_candidates: &[PathBuf], path_env: Option<&str>) -> Option<PathBuf> {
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
pub fn detect_herdr_bin(custom: &str, home: Option<&Path>, path_env: Option<&str>) -> Option<PathBuf> {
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

// 2026-12-01：跨电脑动态探测 Codex config.toml（支持自定义覆盖、CODEX_HOME 与默认 ~/.codex）。
pub fn detect_codex_config(
    custom: &str,
    home: Option<&Path>,
    codex_home: Option<&str>,
    path_env: Option<&str>,
) -> (PathBuf, bool) {
    let path = if !custom.trim().is_empty() {
        expand_tilde(custom, home)
    } else if let Some(dir) = codex_home.map(str::trim).filter(|s| !s.is_empty()) {
        expand_tilde(dir, home).join("config.toml")
    } else if let Some(h) = home {
        h.join(".codex/config.toml")
    } else {
        PathBuf::from(".codex/config.toml")
    };
    let extra = home
        .map(|h| {
            vec![
                h.join(".local/bin/codex.exe"),
                h.join(".local/bin/codex"),
                PathBuf::from("/opt/homebrew/bin/codex"),
                PathBuf::from("/usr/local/bin/codex"),
            ]
        })
        .unwrap_or_default();
    let detected = path.is_file()
        || path.parent().is_some_and(|p| p.is_dir())
        || find_executable("codex", &extra, path_env).is_some();
    (path, detected)
}

// 2026-12-01：跨电脑动态探测 Gemini / Antigravity hooks.json（支持自定义覆盖、GEMINI_CONFIG_DIR 与默认路径）。
pub fn detect_gemini_hooks(
    custom: &str,
    home: Option<&Path>,
    gemini_dir: Option<&str>,
    path_env: Option<&str>,
) -> (PathBuf, bool) {
    let path = if !custom.trim().is_empty() {
        expand_tilde(custom, home)
    } else if let Some(dir) = gemini_dir.map(str::trim).filter(|s| !s.is_empty()) {
        expand_tilde(dir, home).join("hooks.json")
    } else if let Some(h) = home {
        h.join(".gemini/config/hooks.json")
    } else {
        PathBuf::from(".gemini/config/hooks.json")
    };
    let extra = home
        .map(|h| {
            vec![
                h.join(".local/bin/agy.exe"),
                h.join(".local/bin/agy"),
                PathBuf::from("/opt/homebrew/bin/agy"),
                PathBuf::from("/usr/local/bin/agy"),
            ]
        })
        .unwrap_or_default();
    let detected = path.is_file()
        || path.parent().is_some_and(|p| p.is_dir())
        || home.is_some_and(|h| h.join(".gemini").is_dir())
        || find_executable("agy", &extra, path_env).is_some();
    (path, detected)
}

// 2026-12-03：跨电脑动态探测 Claude Code settings.json（支持自定义覆盖、CLAUDE_CONFIG_DIR 与默认 ~/.claude）。
pub fn detect_claude_settings(
    custom: &str,
    home: Option<&Path>,
    claude_dir: Option<&str>,
    path_env: Option<&str>,
) -> (PathBuf, bool) {
    let path = if !custom.trim().is_empty() {
        expand_tilde(custom, home)
    } else if let Some(dir) = claude_dir.map(str::trim).filter(|s| !s.is_empty()) {
        expand_tilde(dir, home).join("settings.json")
    } else if let Some(h) = home {
        h.join(".claude/settings.json")
    } else {
        PathBuf::from(".claude/settings.json")
    };
    let extra = home
        .map(|h| {
            vec![
                h.join(".local/bin/claude.exe"),
                h.join(".local/bin/claude"),
                h.join(".claude/local/claude"),
                PathBuf::from("/opt/homebrew/bin/claude"),
                PathBuf::from("/usr/local/bin/claude"),
            ]
        })
        .unwrap_or_default();
    let detected = path.is_file()
        || path.parent().is_some_and(|p| p.is_dir())
        || find_executable("claude", &extra, path_env).is_some();
    (path, detected)
}

const NOTIFY_SCRIPT: &str = r#"#!/usr/bin/env python3
# 2026-12-01：羊小隅通用任务通知脚本（跨电脑自定位 Socket，提取摘要与项目上下文，短超时不阻塞上游任务）。
import json
import os
import re
import socket
import subprocess
import sys
from pathlib import Path

def truncate(text: str, limit: int) -> str:
    text = " ".join(str(text or "").split())
    return text if len(text) <= limit else text[: limit - 1] + "…"

def clean_markdown(text: str) -> str:
    s = str(text or "").strip()
    if not s:
        return ""
    s = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", s)
    s = s.replace("`", "").replace("**", "").replace("__", "")
    s = re.sub(r"(?m)^\s{0,3}(?:#{1,6}\s*|>\s*|[-*+]\s+)", "", s)
    return " ".join(s.split())

def read_gemini_reply(transcript_path: str) -> str:
    try:
        target = Path(transcript_path)
        sibling = target.with_name("transcript.jsonl")
        src = sibling if sibling.is_file() else target
        if not src.is_file():
            return ""
        size = src.stat().st_size
        with src.open("rb") as f:
            if size > 65536:
                f.seek(size - 65536)
            chunk = f.read().decode("utf-8", errors="ignore")
        for raw_line in reversed(chunk.splitlines()):
            line = raw_line.strip()
            if not line or not line.startswith("{"):
                continue
            try:
                entry = json.loads(line)
            except Exception:
                continue
            if not isinstance(entry, dict) or entry.get("source") != "MODEL":
                continue
            content = entry.get("content")
            if not isinstance(content, str) or not content.strip():
                continue
            for part in content.splitlines():
                cleaned = clean_markdown(part)
                if cleaned:
                    return cleaned
    except Exception:
        return ""
    return ""

def project_name_from_cwd(cwd: str) -> str:
    if not cwd:
        return ""
    try:
        p = Path(cwd).expanduser().resolve()
        home = Path.home().resolve()
        if p == home or not p.name:
            return ""
        return p.name
    except Exception:
        return Path(cwd).name

def main() -> int:
    app_dir = Path(__file__).resolve().parent.parent
    sock_path = app_dir / "notify.sock"
    args = sys.argv[1:]
    source = "cli"
    status = "done"
    title = ""
    body = ""
    context = ""
    terminal_id = ""
    chain_codex = False
    passthrough = []
    i = 0
    while i < len(args):
        arg = args[i]
        if arg == "--source" and i + 1 < len(args):
            source = args[i + 1]
            i += 2
        elif arg == "--status" and i + 1 < len(args):
            status = args[i + 1]
            i += 2
        elif arg == "--title" and i + 1 < len(args):
            title = args[i + 1]
            i += 2
        elif arg == "--body" and i + 1 < len(args):
            body = args[i + 1]
            i += 2
        elif arg == "--context" and i + 1 < len(args):
            context = args[i + 1]
            i += 2
        elif arg == "--terminal" and i + 1 < len(args):
            terminal_id = args[i + 1]
            i += 2
        elif arg == "--chain-codex":
            chain_codex = True
            i += 1
        else:
            passthrough.append(arg)
            i += 1

    if chain_codex:
        prev_file = app_dir / "codex-prev-notify.json"
        if prev_file.is_file():
            try:
                prev_cmd = json.loads(prev_file.read_text(encoding="utf-8"))
                if isinstance(prev_cmd, list) and prev_cmd and all(isinstance(x, str) for x in prev_cmd):
                    if Path(prev_cmd[0]).exists():
                        subprocess.Popen(
                            prev_cmd + passthrough,
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL,
                            start_new_session=True,
                        )
            except Exception:
                pass

    cfg = {"enabled": True, "herdrWatch": True}
    cfg_file = app_dir / "integrations.json"
    if cfg_file.is_file():
        try:
            loaded = json.loads(cfg_file.read_text(encoding="utf-8"))
            if isinstance(loaded, dict):
                cfg.update(loaded)
        except Exception:
            pass
    if not cfg.get("enabled", True):
        return 0

    hc_tid = os.environ.get("HC_TERMINAL_ID", "").strip()

    raw_json = ""
    if passthrough and passthrough[-1].lstrip().startswith("{"):
        raw_json = passthrough[-1]
    elif not sys.stdin.isatty():
        try:
            raw_json = sys.stdin.read(32768)
        except Exception:
            raw_json = ""

    meta = {}
    if raw_json.strip().startswith("{"):
        try:
            parsed = json.loads(raw_json)
            if isinstance(parsed, dict):
                meta = parsed
        except Exception:
            pass

    if meta.get("continuationActive") is True or meta.get("stop_hook_active") is True:
        return 0

    if not title:
        if source == "codex":
            title = "Codex 任务已完成"
        elif source == "gemini":
            title = "Gemini 任务已完成"
        elif source == "claude":
            title = "Claude 等待你的确认" if status == "blocked" else "Claude 任务已完成"
        else:
            title = "任务已完成"

    cwd = str(meta.get("cwd") or "").strip()
    if not body:
        msg = (
            meta.get("last-assistant-message")
            or meta.get("last_assistant_message")
            or meta.get("message")
            or meta.get("title")
            or meta.get("summary")
            or ""
        )
        if msg:
            body = clean_markdown(str(msg))
        elif meta.get("transcriptPath") or meta.get("transcript_path"):
            body = read_gemini_reply(str(meta.get("transcriptPath") or meta.get("transcript_path")))
        if not body:
            last_user = meta.get("lastUserInput") or meta.get("last_user_input") or ""
            cleaned_user = clean_markdown(str(last_user))
            if cleaned_user:
                body = f"已完成：{cleaned_user}"
            else:
                proj = project_name_from_cwd(cwd)
                if proj:
                    body = proj

    eff_tid = terminal_id or hc_tid
    if not context:
        proj = project_name_from_cwd(cwd)
        parts = [p for p in (proj, eff_tid) if p]
        context = " · ".join(parts)

    payload = {
        "source": truncate(source, 24),
        "status": truncate(status, 16),
        "title": truncate(title, 80),
        "body": truncate(body, 140),
        "context": truncate(context, 60),
        "terminalId": truncate(eff_tid, 64) or None,
    }

    if sock_path.exists() and hasattr(socket, "AF_UNIX"):
        try:
            with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
                s.settimeout(0.25)
                s.connect(str(sock_path))
                s.sendall((json.dumps(payload, ensure_ascii=False) + "\n").encode("utf-8"))
            return 0
        except Exception:
            pass

    ep_path = app_dir / "notify-endpoint.json"
    if ep_path.is_file():
        try:
            ep = json.loads(ep_path.read_text(encoding="utf-8"))
            port = int(ep.get("port") or 0)
            token = str(ep.get("token") or "")
            if port > 0 and token:
                tcp_payload = dict(payload, token=token)
                with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
                    s.settimeout(0.25)
                    s.connect(("127.0.0.1", port))
                    s.sendall((json.dumps(tcp_payload, ensure_ascii=False) + "\n").encode("utf-8"))
        except Exception:
            return 0
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
"#;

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

fn escape_toml_basic(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

// 2026-12-01：解析 Codex config.toml 顶层 notify 字符串数组（支持单行和多行格式），避免覆盖文件其余配置和注释。
pub fn parse_top_level_notify(content: &str) -> Option<(usize, usize, Vec<String>)> {
    let mut offset = 0usize;
    let bytes = content.as_bytes();
    while offset < bytes.len() {
        let line_end = content[offset..]
            .find('\n')
            .map(|i| offset + i + 1)
            .unwrap_or(bytes.len());
        let line = &content[offset..line_end];
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            offset = line_end;
            continue;
        }
        if trimmed.starts_with('[') {
            return None;
        }
        if let Some(rest) = trimmed.strip_prefix("notify") {
            let after_key = rest.trim_start();
            if let Some(after_eq) = after_key.strip_prefix('=') {
                let eq_pos = offset + (line.len() - after_key.len()) + 1;
                let arr_rel = after_eq.find('[')?;
                let arr_start = eq_pos + arr_rel;
                let mut i = arr_start;
                let mut depth = 0usize;
                let mut in_double = false;
                let mut in_single = false;
                let mut escaped = false;
                let mut items = Vec::new();
                let mut current = String::new();
                while i < bytes.len() {
                    let ch = content[i..].chars().next()?;
                    let ch_len = ch.len_utf8();
                    if in_double {
                        if escaped {
                            current.push(match ch {
                                'n' => '\n',
                                'r' => '\r',
                                't' => '\t',
                                _ => ch,
                            });
                            escaped = false;
                        } else if ch == '\\' {
                            escaped = true;
                        } else if ch == '"' {
                            in_double = false;
                            items.push(std::mem::take(&mut current));
                        } else {
                            current.push(ch);
                        }
                    } else if in_single {
                        if ch == '\'' {
                            in_single = false;
                            items.push(std::mem::take(&mut current));
                        } else {
                            current.push(ch);
                        }
                    } else {
                        match ch {
                            '"' => in_double = true,
                            '\'' => in_single = true,
                            '[' => depth += 1,
                            ']' => {
                                depth = depth.saturating_sub(1);
                                if depth == 0 {
                                    let mut end = i + ch_len;
                                    while end < bytes.len()
                                        && matches!(bytes[end], b' ' | b'\t' | b'\r')
                                    {
                                        end += 1;
                                    }
                                    if end < bytes.len() && bytes[end] == b'\n' {
                                        end += 1;
                                    }
                                    return Some((offset, end, items));
                                }
                            }
                            _ => {}
                        }
                    }
                    i += ch_len;
                }
                return None;
            }
        }
        offset = line_end;
    }
    None
}

pub fn is_codex_connected(content: &str) -> bool {
    parse_top_level_notify(content)
        .and_then(|(_, _, items)| items.into_iter().next())
        .is_some_and(|first| first.contains("lamby-notify"))
}

fn format_toml_notify(items: &[String]) -> String {
    if items.len() <= 1 {
        let joined = items
            .iter()
            .map(|s| format!("\"{}\"", escape_toml_basic(s)))
            .collect::<Vec<_>>()
            .join(", ");
        return format!("notify = [{joined}]\n");
    }
    let mut out = String::from("notify = [\n");
    for item in items {
        out.push_str(&format!("    \"{}\",\n", escape_toml_basic(item)));
    }
    out.push_str("]\n");
    out
}

pub fn connect_codex(config_path: &Path, app_dir: &Path, script_path: &Path) -> Result<(), String> {
    if let Some(parent) = config_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建 Codex 配置目录：{e}"))?;
    }
    let content = if config_path.exists() {
        fs::read_to_string(config_path).map_err(|e| format!("读取 Codex 配置失败：{e}"))?
    } else {
        String::new()
    };
    let script_str = script_path.to_string_lossy().to_string();
    let new_line = format!(
        "notify = [\"{}\", \"--source\", \"codex\", \"--chain-codex\"]\n",
        escape_toml_basic(&script_str)
    );
    if !content.is_empty() {
        let backup = config_path.with_extension("toml.lamby-backup");
        if !backup.exists() {
            let _ = fs::write(&backup, &content);
        }
    }
    let updated = if let Some((start, end, items)) = parse_top_level_notify(&content) {
        if items.first().is_some_and(|s| s == &script_str) {
            return Ok(());
        }
        if items.first().is_some_and(|s| !s.contains("lamby-notify"))
            && !prev_codex_notify_path(app_dir).exists()
        {
            fs::create_dir_all(app_dir).map_err(|e| format!("创建备份目录失败：{e}"))?;
            let saved = serde_json::to_string_pretty(&items)
                .map_err(|e| format!("保存原 notify 配置失败：{e}"))?;
            fs::write(prev_codex_notify_path(app_dir), format!("{saved}\n"))
                .map_err(|e| format!("写入原 notify 备份失败：{e}"))?;
        }
        format!("{}{}{}", &content[..start], new_line, &content[end..])
    } else if content.is_empty() {
        new_line
    } else {
        format!("{new_line}{content}")
    };
    fs::write(config_path, updated).map_err(|e| format!("写入 Codex 配置失败：{e}"))
}

pub fn disconnect_codex(config_path: &Path, app_dir: &Path) -> Result<(), String> {
    if !config_path.exists() {
        return Ok(());
    }
    let content =
        fs::read_to_string(config_path).map_err(|e| format!("读取 Codex 配置失败：{e}"))?;
    let Some((start, end, items)) = parse_top_level_notify(&content) else {
        return Ok(());
    };
    if !items.first().is_some_and(|s| s.contains("lamby-notify")) {
        return Ok(());
    }
    let prev = fs::read_to_string(prev_codex_notify_path(app_dir))
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
        .filter(|v| !v.is_empty());
    let replacement = prev.map(|v| format_toml_notify(&v)).unwrap_or_default();
    let updated = format!("{}{}{}", &content[..start], replacement, &content[end..]);
    fs::write(config_path, updated).map_err(|e| format!("还原 Codex 配置失败：{e}"))
}

fn posix_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

pub fn is_gemini_connected(content: &str) -> bool {
    serde_json::from_str::<Value>(content)
        .ok()
        .and_then(|v| v.as_object().cloned())
        .is_some_and(|obj| obj.contains_key("lamby-notify"))
}

// 2026-12-01：无损合并 Antigravity/Gemini hooks.json，仅维护 "lamby-notify" 键。
pub fn connect_gemini(hooks_path: &Path, script_path: &Path) -> Result<(), String> {
    if let Some(parent) = hooks_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建 Gemini 配置目录：{e}"))?;
    }
    let mut map = if hooks_path.exists() {
        let raw = fs::read_to_string(hooks_path).map_err(|e| format!("读取 hooks.json 失败：{e}"))?;
        if raw.trim().is_empty() {
            Map::new()
        } else {
            serde_json::from_str::<Value>(&raw)
                .map_err(|e| format!("解析 hooks.json 失败：{e}"))?
                .as_object()
                .cloned()
                .ok_or_else(|| "hooks.json 根节点必须为对象".to_string())?
        }
    } else {
        Map::new()
    };
    let cmd = if cfg!(windows) {
        format!(
            "\"{}\" --source gemini --status done --title \"Gemini 任务已完成\"",
            script_path.to_string_lossy()
        )
    } else {
        format!(
            "{} --source gemini --status done --title 'Gemini 任务已完成'",
            posix_single_quote(&script_path.to_string_lossy())
        )
    };
    map.insert(
        "lamby-notify".into(),
        json!({
            "Stop": [
                {
                    "type": "command",
                    "command": cmd,
                    "timeout": 5
                }
            ]
        }),
    );
    let out = serde_json::to_string_pretty(&Value::Object(map))
        .map_err(|e| format!("序列化 hooks.json 失败：{e}"))?;
    fs::write(hooks_path, format!("{out}\n")).map_err(|e| format!("写入 hooks.json 失败：{e}"))
}

pub fn disconnect_gemini(hooks_path: &Path) -> Result<(), String> {
    if !hooks_path.exists() {
        return Ok(());
    }
    let raw = fs::read_to_string(hooks_path).map_err(|e| format!("读取 hooks.json 失败：{e}"))?;
    if raw.trim().is_empty() {
        return Ok(());
    }
    let mut map = serde_json::from_str::<Value>(&raw)
        .map_err(|e| format!("解析 hooks.json 失败：{e}"))?
        .as_object()
        .cloned()
        .ok_or_else(|| "hooks.json 根节点必须为对象".to_string())?;
    if map.remove("lamby-notify").is_none() {
        return Ok(());
    }
    let out = serde_json::to_string_pretty(&Value::Object(map))
        .map_err(|e| format!("序列化 hooks.json 失败：{e}"))?;
    fs::write(hooks_path, format!("{out}\n")).map_err(|e| format!("写入 hooks.json 失败：{e}"))
}

// 2026-12-03：检查 Claude Code settings.json 中是否已接入 lamby-notify Hook。
fn hook_entry_has_lamby(entry: &Value) -> bool {
    if entry
        .get("command")
        .and_then(|v| v.as_str())
        .is_some_and(|c| c.contains("lamby-notify"))
    {
        return true;
    }
    entry
        .get("hooks")
        .and_then(|v| v.as_array())
        .is_some_and(|arr| {
            arr.iter().any(|h| {
                h.get("command")
                    .and_then(|v| v.as_str())
                    .is_some_and(|c| c.contains("lamby-notify"))
            })
        })
}

pub fn is_claude_connected(content: &str) -> bool {
    let Ok(val) = serde_json::from_str::<Value>(content) else {
        return false;
    };
    let Some(hooks) = val.get("hooks").and_then(|v| v.as_object()) else {
        return false;
    };
    ["Stop", "Notification"].iter().any(|event| {
        hooks
            .get(*event)
            .and_then(|v| v.as_array())
            .is_some_and(|arr| arr.iter().any(hook_entry_has_lamby))
    })
}

// 2026-12-03：无损合并 Claude Code settings.json，为 Stop（完成）与 Notification（等待确认）挂载 lamby-notify。
pub fn connect_claude(settings_path: &Path, script_path: &Path) -> Result<(), String> {
    if let Some(parent) = settings_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建 Claude 配置目录：{e}"))?;
    }
    let mut root = if settings_path.exists() {
        let raw =
            fs::read_to_string(settings_path).map_err(|e| format!("读取 Claude 设置失败：{e}"))?;
        if !raw.trim().is_empty() {
            let backup = settings_path.with_extension("json.lamby-backup");
            if !backup.exists() {
                let _ = fs::write(&backup, &raw);
            }
            serde_json::from_str::<Value>(&raw)
                .map_err(|e| format!("解析 Claude settings.json 失败：{e}"))?
                .as_object()
                .cloned()
                .ok_or_else(|| "Claude settings.json 根节点必须为对象".to_string())?
        } else {
            Map::new()
        }
    } else {
        Map::new()
    };

    let mut hooks = root
        .get("hooks")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();

    let stop_cmd = if cfg!(windows) {
        format!(
            "\"{}\" --source claude --status done --title \"Claude 任务已完成\"",
            script_path.to_string_lossy()
        )
    } else {
        format!(
            "{} --source claude --status done --title 'Claude 任务已完成'",
            posix_single_quote(&script_path.to_string_lossy())
        )
    };
    let notify_cmd = if cfg!(windows) {
        format!(
            "\"{}\" --source claude --status blocked --title \"Claude 等待你的确认\"",
            script_path.to_string_lossy()
        )
    } else {
        format!(
            "{} --source claude --status blocked --title 'Claude 等待你的确认'",
            posix_single_quote(&script_path.to_string_lossy())
        )
    };

    for (event, cmd) in [("Stop", stop_cmd), ("Notification", notify_cmd)] {
        let mut arr = hooks
            .get(event)
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        arr.retain(|item| !hook_entry_has_lamby(item));
        arr.push(json!({
            "hooks": [
                {
                    "type": "command",
                    "command": cmd,
                    "timeout": 5
                }
            ]
        }));
        hooks.insert(event.into(), Value::Array(arr));
    }
    root.insert("hooks".into(), Value::Object(hooks));
    let out = serde_json::to_string_pretty(&Value::Object(root))
        .map_err(|e| format!("序列化 Claude settings.json 失败：{e}"))?;
    fs::write(settings_path, format!("{out}\n"))
        .map_err(|e| format!("写入 Claude settings.json 失败：{e}"))
}

// 2026-12-03：无损断开 Claude Code 接入，仅移除 lamby-notify 条目，完整保留其余设置与其他 Hook。
pub fn disconnect_claude(settings_path: &Path) -> Result<(), String> {
    if !settings_path.exists() {
        return Ok(());
    }
    let raw =
        fs::read_to_string(settings_path).map_err(|e| format!("读取 Claude 设置失败：{e}"))?;
    if raw.trim().is_empty() {
        return Ok(());
    }
    let mut root = serde_json::from_str::<Value>(&raw)
        .map_err(|e| format!("解析 Claude settings.json 失败：{e}"))?
        .as_object()
        .cloned()
        .ok_or_else(|| "Claude settings.json 根节点必须为对象".to_string())?;
    let Some(mut hooks) = root.get("hooks").and_then(|v| v.as_object()).cloned() else {
        return Ok(());
    };
    let mut changed = false;
    for event in ["Stop", "Notification"] {
        if let Some(mut arr) = hooks.get(event).and_then(|v| v.as_array()).cloned() {
            let before = arr.len();
            arr.retain(|item| !hook_entry_has_lamby(item));
            if arr.len() != before {
                changed = true;
                if arr.is_empty() {
                    hooks.remove(event);
                } else {
                    hooks.insert(event.into(), Value::Array(arr));
                }
            }
        }
    }
    if !changed {
        return Ok(());
    }
    if hooks.is_empty() {
        root.remove("hooks");
    } else {
        root.insert("hooks".into(), Value::Object(hooks));
    }
    let out = serde_json::to_string_pretty(&Value::Object(root))
        .map_err(|e| format!("序列化 Claude settings.json 失败：{e}"))?;
    fs::write(settings_path, format!("{out}\n"))
        .map_err(|e| format!("写入 Claude settings.json 失败：{e}"))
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
    }
}

pub fn parse_herdr_ls(json_text: &str) -> Result<Vec<HerdrAgentState>, String> {
    let root: Value =
        serde_json::from_str(json_text).map_err(|e| format!("解析 herdr-app 输出失败：{e}"))?;
    let mut out = Vec::new();
    let Some(spaces) = root.get("spaces").and_then(|v| v.as_array()) else {
        return Ok(out);
    };
    for space in spaces {
        let space_name = space
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let Some(tabs) = space.get("tabs").and_then(|v| v.as_array()) else {
            continue;
        };
        for tab in tabs {
            let tab_name = tab
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let Some(terminals) = tab.get("terminals").and_then(|v| v.as_array()) else {
                continue;
            };
            for term in terminals {
                collect_herdr_terminal(term, &space_name, &tab_name, &mut out);
                if let Some(subs) = term.get("sub_agents").and_then(|v| v.as_array()) {
                    for sub in subs {
                        collect_herdr_terminal(sub, &space_name, &tab_name, &mut out);
                    }
                }
            }
        }
    }
    Ok(out)
}

fn collect_herdr_terminal(
    term: &Value,
    space_name: &str,
    tab_name: &str,
    out: &mut Vec<HerdrAgentState>,
) {
    let Some(terminal) = term.get("terminal").and_then(|v| v.as_str()) else {
        return;
    };
    let Some(status) = term.get("status").and_then(|v| v.as_str()) else {
        return;
    };
    let app = term
        .get("app")
        .and_then(|v| v.as_str())
        .unwrap_or("agent")
        .to_string();
    let name = term
        .get("name")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    out.push(HerdrAgentState {
        terminal: terminal.to_string(),
        app,
        status: status.to_string(),
        space_name: space_name.to_string(),
        tab_name: tab_name.to_string(),
        name,
    });
}

fn display_app(app: &str) -> &str {
    match app.to_lowercase().as_str() {
        "codex" => "Codex",
        "antigravity" | "gemini" => "Gemini",
        "claude" | "claude-code" => "Claude",
        "pi" => "Pi",
        _ => "Agent",
    }
}

// 2026-12-03：从 Herdr 终端快照统计正在运行（working）的 Agent 数量与去重应用名。
pub fn summarize_herdr_working(current: &[HerdrAgentState]) -> AgentActivity {
    let mut working_count = 0usize;
    let mut working_apps = Vec::new();
    for item in current {
        if item.status == "working" {
            working_count += 1;
            let label = display_app(&item.app).to_string();
            if !working_apps.contains(&label) {
                working_apps.push(label);
            }
        }
    }
    AgentActivity {
        working_count,
        working_apps,
    }
}

// 2026-12-01：跨电脑探测 hc（herdr-core）可执行文件，用于读取终端标题、工作目录与屏幕确认信息。
pub fn detect_hc_bin(
    herdr_bin: Option<&Path>,
    home: Option<&Path>,
    path_env: Option<&str>,
) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(dir) = herdr_bin.and_then(|p| p.parent()) {
        if cfg!(target_os = "windows") {
            candidates.push(dir.join("hc.exe"));
        }
        candidates.push(dir.join("hc"));
    }
    if let Some(h) = home {
        candidates.push(h.join(".local/bin/hc.exe"));
        candidates.push(h.join(".local/bin/hc"));
        candidates.push(h.join(".cargo/bin/hc.exe"));
        candidates.push(h.join(".cargo/bin/hc"));
    }
    candidates.push(PathBuf::from("/opt/homebrew/bin/hc"));
    candidates.push(PathBuf::from("/usr/local/bin/hc"));
    find_executable("hc", &candidates, path_env)
}

pub fn is_generic_tab_name(name: &str) -> bool {
    let trimmed = name.trim();
    trimmed.is_empty() || trimmed.bytes().all(|b| b.is_ascii_digit())
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let prefix: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{prefix}…")
}

// 2026-12-01：生成精简的来源位置上下文（优先真实项目目录名，忽略纯数字默认标签页，附带终端编号）。
pub fn format_herdr_context(
    space_name: &str,
    tab_name: &str,
    cwd: Option<&str>,
    home: Option<&Path>,
    terminal_id: Option<&str>,
) -> String {
    let cwd_label = cwd
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|raw| {
            let p = Path::new(raw);
            if home.is_some_and(|h| h == p) {
                return None;
            }
            p.file_name()
                .and_then(|n| n.to_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
        });
    let space_trimmed = space_name.trim();
    let loc = cwd_label
        .as_deref()
        .or((!space_trimmed.is_empty()).then_some(space_trimmed))
        .unwrap_or("");
    let mut parts: Vec<String> = Vec::new();
    if !loc.is_empty() {
        parts.push(loc.to_string());
    }
    let tab_trimmed = tab_name.trim();
    if !is_generic_tab_name(tab_trimmed) && tab_trimmed != loc {
        parts.push(tab_trimmed.to_string());
    }
    if let Some(tid) = terminal_id.map(str::trim).filter(|s| !s.is_empty()) {
        parts.push(tid.to_string());
    }
    parts.join(" · ")
}

// 2026-12-01：清理终端标题中的项目路径后缀（如 "任务标题 | project..." -> "任务标题"）。
pub fn clean_terminal_title(raw: &str) -> String {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let base = collapsed
        .split(" | ")
        .next()
        .unwrap_or(&collapsed)
        .trim();
    truncate_chars(base, 80)
}

// 2026-12-01：解析 `hc get <tid> --json` 输出，提取标题与当前工作目录。
pub fn parse_hc_get_meta(json_text: &str) -> (String, Option<String>) {
    let Ok(val) = serde_json::from_str::<Value>(json_text) else {
        return (String::new(), None);
    };
    let title = val
        .get("title")
        .and_then(|v| v.as_str())
        .map(clean_terminal_title)
        .unwrap_or_default();
    let cwd = val
        .get("foreground")
        .and_then(|fg| fg.get("cwd"))
        .and_then(|v| v.as_str())
        .or_else(|| val.get("cwd").and_then(|v| v.as_str()))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    (title, cwd)
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    while let Some(c) = chars.next() {
                        if c == '\x07' {
                            break;
                        }
                        if c == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn is_box_or_divider_line(line: &str) -> bool {
    !line.is_empty()
        && line.chars().all(|c| {
            c.is_whitespace()
                || matches!(
                    c,
                    '─' | '━'
                        | '═'
                        | '│'
                        | '┌'
                        | '┐'
                        | '└'
                        | '┘'
                        | '╭'
                        | '╮'
                        | '╰'
                        | '╯'
                        | '├'
                        | '┤'
                        | '┬'
                        | '┴'
                        | '┼'
                        | '·'
                        | '•'
                        | '-'
                        | '='
                        | '_'
                        | '~'
                )
        })
}

fn is_tui_chrome_line(line: &str) -> bool {
    if is_box_or_divider_line(line) || matches!(line, ">" | "❯" | "$" | "%" | "…") {
        return true;
    }
    if line
        .chars()
        .next()
        .is_some_and(|c| "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏⡿⣟⣯⣷⣾⣽⣻⢿".contains(c))
    {
        return true;
    }
    let lower = line.to_lowercase();
    [
        "esc to cancel",
        "ctrl+o to expand",
        "shift+tab",
        "auto ·",
        "plan ·",
        "accept-edits",
        "orchestrator",
        "running command",
        "thought for",
    ]
    .iter()
    .any(|pat| lower.contains(pat))
}

fn is_short_option_line(line: &str) -> bool {
    let char_len = line.chars().count();
    if char_len > 14 {
        return false;
    }
    let lower = line.to_lowercase();
    lower.starts_with(|c: char| c.is_ascii_digit())
        || lower == "y/n"
        || lower == "[y/n]"
        || lower == "(y/n)"
        || lower == "yes"
        || lower == "no"
}

// 2026-12-01：从 `hc read` 终端屏幕尾部提取有效确认提示或最新输出摘要，过滤 TUI 边框与底栏噪声。
pub fn extract_terminal_snippet(screen_text: &str, status: &str) -> String {
    let cleaned = strip_ansi(screen_text);
    let non_empty: Vec<String> = cleaned
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .map(|l| {
            l.trim_matches(|c: char| matches!(c, '│' | '┃' | '▌' | '▐'))
                .trim()
                .to_string()
        })
        .filter(|l| !l.is_empty())
        .collect();
    let tail_start = non_empty.len().saturating_sub(40);
    let filtered: Vec<&str> = non_empty[tail_start..]
        .iter()
        .map(String::as_str)
        .filter(|l| !is_tui_chrome_line(l))
        .collect();

    if status == "blocked" {
        let cues = [
            "allow", "approve", "confirm", "bypass", "command", "run ", "execute", "允许",
            "确认", "授权", "执行", "是否", "？", "?",
        ];
        for line in filtered.iter().rev() {
            if is_short_option_line(line) {
                continue;
            }
            let lower = line.to_lowercase();
            if cues.iter().any(|c| lower.contains(c)) {
                return truncate_chars(line, 90);
            }
        }
    }

    for line in filtered.iter().rev() {
        if !is_short_option_line(line) {
            return truncate_chars(line, 90);
        }
    }
    String::new()
}

// 2026-12-01：用 hc 元数据与终端尾部摘要富化 Herdr 提醒内容，替换千篇一律的 "空间 · 1"。
pub fn apply_herdr_enrichment(
    alert: &mut ExternalAlert,
    state: &HerdrAgentState,
    hc_title: &str,
    hc_cwd: Option<&str>,
    screen_snippet: &str,
    home: Option<&Path>,
) {
    alert.context = format_herdr_context(
        &state.space_name,
        &state.tab_name,
        hc_cwd,
        home,
        Some(&state.terminal),
    );
    let snippet = screen_snippet.trim();
    let title = hc_title.trim();
    alert.body = if alert.status == "blocked" {
        if !snippet.is_empty() {
            snippet.to_string()
        } else if !title.is_empty() {
            title.to_string()
        } else {
            "等待你在终端中确认操作".to_string()
        }
    } else if !title.is_empty() {
        title.to_string()
    } else if !snippet.is_empty() {
        snippet.to_string()
    } else {
        "任务已完成，点击查看结果".to_string()
    };
}

// 2026-12-01：Herdr 状态变化检测（首次冷启动只建基线；捕获 working->done、聚焦窗格 working->idle 及 blocked 跃迁）。
pub fn diff_herdr_states(
    prev: &mut HashMap<String, String>,
    initialized: &mut bool,
    current: &[HerdrAgentState],
    now_rfc3339: &str,
) -> Vec<ExternalAlert> {
    if !*initialized {
        for item in current {
            prev.insert(item.terminal.clone(), item.status.clone());
        }
        *initialized = true;
        return Vec::new();
    }
    let mut alerts = Vec::new();
    let mut next_map = HashMap::with_capacity(current.len());
    for item in current {
        let old = prev.get(&item.terminal).map(String::as_str);
        let became_done = (item.status == "done" && old != Some("done"))
            || (item.status == "idle" && old == Some("working"));
        if became_done {
            let label = item
                .name
                .as_deref()
                .unwrap_or_else(|| display_app(&item.app));
            alerts.push(ExternalAlert {
                id: Uuid::new_v4().to_string(),
                source: "herdr".into(),
                status: "done".into(),
                title: format!("{label} 任务已完成"),
                body: "任务已完成，点击查看结果".into(),
                context: format_herdr_context(
                    &item.space_name,
                    &item.tab_name,
                    None,
                    None,
                    Some(&item.terminal),
                ),
                terminal_id: Some(item.terminal.clone()),
                created_at: now_rfc3339.to_string(),
            });
        } else if item.status == "blocked" && old != Some("blocked") {
            let label = item
                .name
                .as_deref()
                .unwrap_or_else(|| display_app(&item.app));
            alerts.push(ExternalAlert {
                id: Uuid::new_v4().to_string(),
                source: "herdr".into(),
                status: "blocked".into(),
                title: format!("{label} 等待你确认"),
                body: "等待你在终端中确认操作".into(),
                context: format_herdr_context(
                    &item.space_name,
                    &item.tab_name,
                    None,
                    None,
                    Some(&item.terminal),
                ),
                terminal_id: Some(item.terminal.clone()),
                created_at: now_rfc3339.to_string(),
            });
        }
        next_map.insert(item.terminal.clone(), item.status.clone());
    }
    *prev = next_map;
    alerts
}

// 2026-12-01：Windows 回环 TCP 通知校验本地随机令牌，避免其他本机进程伪造气泡。
pub fn build_alert_from_tcp_line(line: &str, expected_token: &str) -> Result<ExternalAlert, String> {
    if line.len() > 8192 {
        return Err("通知内容过长".into());
    }
    let val: Value =
        serde_json::from_str(line).map_err(|e| format!("无效的通知载荷：{e}"))?;
    let token = val
        .get("token")
        .and_then(|v| v.as_str())
        .unwrap_or("");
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
    Ok(ExternalAlert {
        id: Uuid::new_v4().to_string(),
        source: if source.is_empty() { "cli".into() } else { source },
        status: if status.is_empty() { "done".into() } else { status },
        title: if title.is_empty() { "任务已完成".into() } else { title },
        body,
        context,
        terminal_id,
        created_at: Local::now().to_rfc3339(),
    })
}

// 2026-12-01：仅自动消除已被处理的“等待确认 (blocked)”提醒；“已完成 (done)”提醒保留到用户点掉或被同终端新通知替换。
pub fn reconcile_herdr_alerts(
    queue: &mut VecDeque<ExternalAlert>,
    current: &[HerdrAgentState],
) -> bool {
    let status_map: HashMap<&str, &str> = current
        .iter()
        .map(|s| (s.terminal.as_str(), s.status.as_str()))
        .collect();
    let before = queue.len();
    queue.retain(|alert| {
        if alert.source != "herdr" || alert.status != "blocked" {
            return true;
        }
        match alert.terminal_id.as_deref() {
            Some(tid) => status_map.get(tid).is_some_and(|st| *st == "blocked"),
            None => true,
        }
    });
    queue.len() != before
}

// 2026-12-01：同一终端完成通知在短窗口内去重，避免 Hook 与 Herdr 轮询重复弹窗或覆盖更丰富的 Hook 摘要。
#[derive(Default, Debug)]
pub struct DoneDeduper {
    entries: HashMap<String, (u64, bool)>,
}

impl DoneDeduper {
    const WINDOW_MS: u64 = 12_000;
    const PRUNE_MS: u64 = 60_000;

    fn prune(&mut self, now_ms: u64) {
        self.entries
            .retain(|_, (ts, _)| now_ms.saturating_sub(*ts) <= Self::PRUNE_MS);
    }

    // Hook 先到时返回 false（正常发系统通知）；若 12s 内 Herdr 已发过系统通知，返回 true（仅升级气泡摘要，不重复系统弹窗）。
    pub fn record_hook_done(&mut self, tid: &str, now_ms: u64) -> bool {
        self.prune(now_ms);
        let suppress_os = self
            .entries
            .get(tid)
            .is_some_and(|(ts, from_hook)| !*from_hook && now_ms.saturating_sub(*ts) <= Self::WINDOW_MS);
        self.entries.insert(tid.to_string(), (now_ms, true));
        suppress_os
    }

    // 若 12s 内 Hook 已记录同一终端完成，则跳过 Herdr 轮询的重复完成通知。
    pub fn should_emit_herdr_done(&mut self, tid: &str, now_ms: u64) -> bool {
        self.prune(now_ms);
        if self
            .entries
            .get(tid)
            .is_some_and(|(ts, _)| now_ms.saturating_sub(*ts) <= Self::WINDOW_MS)
        {
            return false;
        }
        self.entries.insert(tid.to_string(), (now_ms, false));
        true
    }
}

// 2026-12-01：同一终端或同来源独立工具新通知自动替换旧气泡，避免过期消息堆积。
pub fn push_alert(queue: &mut VecDeque<ExternalAlert>, alert: ExternalAlert) -> Vec<ExternalAlert> {
    if let Some(tid) = alert.terminal_id.as_deref() {
        queue.retain(|existing| existing.terminal_id.as_deref() != Some(tid));
    } else if matches!(alert.source.as_str(), "codex" | "gemini" | "claude") {
        queue.retain(|existing| {
            !(existing.terminal_id.is_none() && existing.source == alert.source)
        });
    }
    if queue.len() >= MAX_ALERTS {
        queue.pop_back();
    }
    queue.push_front(alert);
    queue.iter().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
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

        // 同状态再次轮询不重复触发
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
        // blocked 被处理（变为 working）或终端关闭时自动消除；done 保留。
        assert!(reconcile_herdr_alerts(&mut q, &current));
        let ids: Vec<&str> = q.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, vec!["h2", "h3", "c1"]);

        // 切回查看 t2 后 done -> idle，done 提醒仍然保留直到用户确认。
        let after_view = vec![HerdrAgentState {
            terminal: "t2".into(),
            app: "codex".into(),
            status: "idle".into(),
            space_name: "Lamby".into(),
            tab_name: "1".into(),
            name: None,
        }];
        assert!(!reconcile_herdr_alerts(&mut q, &after_view));
        let ids2: Vec<&str> = q.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids2, vec!["h2", "h3", "c1"]);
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
        // Hook 先到：发 OS 通知；随后 12s 内 Herdr 轮询应跳过重复。
        assert!(!d.record_hook_done("t1", 1_000));
        assert!(!d.should_emit_herdr_done("t1", 3_000));

        // Herdr 先到：正常推送；随后 12s 内 Hook 到达允许升级队列但抑制重复 OS 通知。
        assert!(d.should_emit_herdr_done("t2", 2_000));
        assert!(d.record_hook_done("t2", 3_500));

        // 超过 12s 窗口视为下一轮任务。
        assert!(!d.record_hook_done("t2", 20_000));
        assert!(d.should_emit_herdr_done("t1", 20_000));
    }

    // 2026-12-01：公开仓库脱敏为通用示例路径，继续完整验证标签去重、前端目录优先与终端噪声清洗逻辑。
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
            format_herdr_context("Lamby", "build", Some("/Users/demo/projects/Lamby"), Some(home), Some("t1")),
            "Lamby · build · t1"
        );

        let hc_json = r#"{"title":"修复列表筛选状态异常 | demo-web-app...","cwd":"/Users/demo/work/Workspace","foreground":{"cwd":"/Users/demo/work/demo-web-app"}}"#;
        let (title, cwd) = parse_hc_get_meta(hc_json);
        assert_eq!(title, "修复列表筛选状态异常");
        assert_eq!(
            cwd.as_deref(),
            Some("/Users/demo/work/demo-web-app")
        );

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
    fn tcp_alert_requires_matching_local_token() {
        let valid = r#"{"source":"gemini","status":"done","title":"Gemini 任务已完成","body":"已完成检查","context":"Lamby · t1","token":"secret-123"}"#;
        let alert = build_alert_from_tcp_line(valid, "secret-123").unwrap();
        assert_eq!(alert.source, "gemini");
        assert_eq!(alert.body, "已完成检查");
        assert_eq!(alert.context, "Lamby · t1");

        assert!(build_alert_from_tcp_line(valid, "wrong").is_err());
        let missing = r#"{"source":"gemini","status":"done","title":"无令牌"}"#;
        assert!(build_alert_from_tcp_line(missing, "secret-123").is_err());
    }

    // 2026-12-03：Claude Code settings.json 无损接入与断开，保留用户其余设置和其他 Hook，且重复接入幂等。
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
        assert_eq!(parsed["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert_eq!(parsed["hooks"]["Notification"].as_array().unwrap().len(), 1);

        disconnect_claude(&settings).unwrap();
        let after = fs::read_to_string(&settings).unwrap();
        assert!(!is_claude_connected(&after));
        let parsed_after: Value = serde_json::from_str(&after).unwrap();
        assert_eq!(parsed_after["model"], "claude-sonnet-4");
        assert_eq!(parsed_after["hooks"]["Stop"].as_array().unwrap().len(), 1);
        assert!(parsed_after["hooks"].get("Notification").is_none());
    }

    // 2026-12-03：统计 Herdr 中正在运行的 Agent 数量与去重应用名，驱动小羊绿呼吸指示点。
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
}
