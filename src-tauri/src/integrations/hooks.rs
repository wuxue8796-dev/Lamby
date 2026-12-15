// 2026-12-14：从 integrations.rs 拆出 Codex / Gemini / Claude Code 探测与无损 Hook 挂载逻辑；Claude Code 补齐 UserPromptSubmit -> working 三态。
use super::{expand_tilde, find_executable, prev_codex_notify_path};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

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
        let raw =
            fs::read_to_string(hooks_path).map_err(|e| format!("读取 hooks.json 失败：{e}"))?;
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
    ["UserPromptSubmit", "Stop", "Notification"]
        .iter()
        .any(|event| {
            hooks
                .get(*event)
                .and_then(|v| v.as_array())
                .is_some_and(|arr| arr.iter().any(hook_entry_has_lamby))
        })
}

// 2026-12-03：无损合并 Claude Code settings.json，为 Stop（完成）与 Notification（等待确认）挂载 lamby-notify。
// 2026-12-14：补挂 UserPromptSubmit -> --status working，让独立运行的 Claude Code 也具备完整三态呼吸绿点。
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

    let (working_cmd, stop_cmd, notify_cmd) = if cfg!(windows) {
        let p = script_path.to_string_lossy();
        (
            format!("\"{p}\" --source claude --status working"),
            format!("\"{p}\" --source claude --status done --title \"Claude 任务已完成\""),
            format!("\"{p}\" --source claude --status blocked --title \"Claude 等待你的确认\""),
        )
    } else {
        let p = posix_single_quote(&script_path.to_string_lossy());
        (
            format!("{p} --source claude --status working"),
            format!("{p} --source claude --status done --title 'Claude 任务已完成'"),
            format!("{p} --source claude --status blocked --title 'Claude 等待你的确认'"),
        )
    };

    for (event, cmd) in [
        ("UserPromptSubmit", working_cmd),
        ("Stop", stop_cmd),
        ("Notification", notify_cmd),
    ] {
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
    for event in ["UserPromptSubmit", "Stop", "Notification"] {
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

// 2026-12-15：跨电脑探测 Cursor ~/.cursor/hooks.json。
pub fn detect_cursor_hooks(
    custom: &str,
    home: Option<&Path>,
    path_env: Option<&str>,
) -> (PathBuf, bool) {
    let path = if !custom.trim().is_empty() {
        expand_tilde(custom, home)
    } else if let Some(h) = home {
        h.join(".cursor/hooks.json")
    } else {
        PathBuf::from(".cursor/hooks.json")
    };
    let extra = vec![
        PathBuf::from("/Applications/Cursor.app/Contents/MacOS/Cursor"),
        PathBuf::from("/usr/local/bin/cursor"),
        PathBuf::from("/opt/homebrew/bin/cursor"),
    ];
    let detected = path.is_file()
        || path.parent().is_some_and(|p| p.is_dir())
        || Path::new("/Applications/Cursor.app").is_dir()
        || find_executable("cursor", &extra, path_env).is_some();
    (path, detected)
}

pub fn is_cursor_connected(content: &str) -> bool {
    let Ok(val) = serde_json::from_str::<Value>(content) else {
        return false;
    };
    let Some(hooks) = val.get("hooks").and_then(|v| v.as_object()) else {
        return false;
    };
    ["beforeSubmitPrompt", "stop"].iter().any(|event| {
        hooks
            .get(*event)
            .and_then(|v| v.as_array())
            .is_some_and(|arr| arr.iter().any(hook_entry_has_lamby))
    })
}

// 2026-12-15：无损合并 Cursor ~/.cursor/hooks.json，挂载 beforeSubmitPrompt(working) 与 stop(done)，不影响用户其它钩子。
pub fn connect_cursor(hooks_path: &Path, script_path: &Path) -> Result<(), String> {
    if let Some(parent) = hooks_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建 Cursor 配置目录：{e}"))?;
    }
    let mut root = if hooks_path.exists() {
        let raw =
            fs::read_to_string(hooks_path).map_err(|e| format!("读取 Cursor hooks.json 失败：{e}"))?;
        if !raw.trim().is_empty() {
            let backup = hooks_path.with_extension("json.lamby-backup");
            if !backup.exists() {
                let _ = fs::write(&backup, &raw);
            }
            serde_json::from_str::<Value>(&raw)
                .map_err(|e| format!("解析 Cursor hooks.json 失败：{e}"))?
                .as_object()
                .cloned()
                .ok_or_else(|| "Cursor hooks.json 根节点必须为对象".to_string())?
        } else {
            Map::new()
        }
    } else {
        Map::new()
    };
    root.entry("version".to_string()).or_insert_with(|| json!(1));
    let mut hooks = root
        .get("hooks")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();

    let (working_cmd, stop_cmd) = if cfg!(windows) {
        let p = script_path.to_string_lossy();
        (
            format!("\"{p}\" --source cursor --status working --app Cursor"),
            format!("\"{p}\" --source cursor --status done --app Cursor --title \"Cursor 任务已完成\""),
        )
    } else {
        let p = posix_single_quote(&script_path.to_string_lossy());
        (
            format!("{p} --source cursor --status working --app Cursor"),
            format!("{p} --source cursor --status done --app Cursor --title 'Cursor 任务已完成'"),
        )
    };

    for (event, cmd) in [("beforeSubmitPrompt", working_cmd), ("stop", stop_cmd)] {
        let mut arr = hooks
            .get(event)
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        arr.retain(|item| !hook_entry_has_lamby(item));
        arr.push(json!({
            "command": cmd,
            "timeout": 5
        }));
        hooks.insert(event.into(), Value::Array(arr));
    }
    root.insert("hooks".into(), Value::Object(hooks));
    let out = serde_json::to_string_pretty(&Value::Object(root))
        .map_err(|e| format!("序列化 Cursor hooks.json 失败：{e}"))?;
    fs::write(hooks_path, format!("{out}\n"))
        .map_err(|e| format!("写入 Cursor hooks.json 失败：{e}"))
}

pub fn disconnect_cursor(hooks_path: &Path) -> Result<(), String> {
    if !hooks_path.exists() {
        return Ok(());
    }
    let raw =
        fs::read_to_string(hooks_path).map_err(|e| format!("读取 Cursor hooks.json 失败：{e}"))?;
    if raw.trim().is_empty() {
        return Ok(());
    }
    let mut root = serde_json::from_str::<Value>(&raw)
        .map_err(|e| format!("解析 Cursor hooks.json 失败：{e}"))?
        .as_object()
        .cloned()
        .ok_or_else(|| "Cursor hooks.json 根节点必须为对象".to_string())?;
    let Some(mut hooks) = root.get("hooks").and_then(|v| v.as_object()).cloned() else {
        return Ok(());
    };
    let mut changed = false;
    for event in ["beforeSubmitPrompt", "stop"] {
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
    root.insert("hooks".into(), Value::Object(hooks));
    let out = serde_json::to_string_pretty(&Value::Object(root))
        .map_err(|e| format!("序列化 Cursor hooks.json 失败：{e}"))?;
    fs::write(hooks_path, format!("{out}\n"))
        .map_err(|e| format!("写入 Cursor hooks.json 失败：{e}"))
}

const OPENCODE_MARKER: &str = "// lamby-notify-plugin";

// 2026-12-15：跨电脑探测 OpenCode 插件路径（~/.config/opencode/plugins/lamby-notify.js）。
pub fn detect_opencode_plugin(
    custom: &str,
    home: Option<&Path>,
    path_env: Option<&str>,
) -> (PathBuf, bool) {
    let path = if !custom.trim().is_empty() {
        expand_tilde(custom, home)
    } else if let Some(h) = home {
        h.join(".config/opencode/plugins/lamby-notify.js")
    } else {
        PathBuf::from(".config/opencode/plugins/lamby-notify.js")
    };
    let extra = home
        .map(|h| {
            vec![
                h.join(".opencode/bin/opencode"),
                h.join(".local/bin/opencode"),
                PathBuf::from("/opt/homebrew/bin/opencode"),
                PathBuf::from("/usr/local/bin/opencode"),
            ]
        })
        .unwrap_or_default();
    let detected = path.is_file()
        || path
            .parent()
            .and_then(|p| p.parent())
            .is_some_and(|p| p.is_dir())
        || find_executable("opencode", &extra, path_env).is_some();
    (path, detected)
}

pub fn is_opencode_connected(content: &str) -> bool {
    content.contains(OPENCODE_MARKER) && content.contains("lamby-notify")
}

// 2026-12-15：生成独立的 OpenCode ESM 插件文件，监听 session.idle / permission.asked / session.status 并异步调用 lamby-notify。
pub fn connect_opencode(plugin_path: &Path, script_path: &Path) -> Result<(), String> {
    if let Some(parent) = plugin_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建 OpenCode 插件目录：{e}"))?;
    }
    let script_json = serde_json::to_string(&script_path.to_string_lossy().to_string())
        .map_err(|e| format!("序列化通知脚本路径失败：{e}"))?;
    let body = format!(
        r#"{OPENCODE_MARKER}
import {{ spawn }} from "node:child_process";

const LAMBY_NOTIFY = {script_json};

function notify(status, title, body, cwd) {{
  try {{
    const args = ["--source", "opencode", "--status", status, "--title", title];
    if (body) args.push("--body", String(body).slice(0, 140));
    if (cwd) args.push("--cwd", String(cwd));
    const child = spawn(LAMBY_NOTIFY, args, {{ detached: true, stdio: "ignore" }});
    child.unref();
  }} catch {{}}
}}

export const LambyNotifyPlugin = async ({{ directory }}) => ({{
  event: async ({{ event }}) => {{
    if (!event || !event.type) return;
    if (event.type === "session.status" && event.properties?.status?.type === "busy") {{
      notify("working", "OpenCode 正在处理", "", directory);
    }} else if (event.type === "session.idle") {{
      notify("done", "OpenCode 任务已完成", "", directory);
    }} else if (event.type === "permission.asked") {{
      const detail = event.properties?.permission || event.properties?.pattern || "";
      notify("blocked", "OpenCode 等待你的确认", detail, directory);
    }}
  }},
}});
"#
    );
    fs::write(plugin_path, body).map_err(|e| format!("写入 OpenCode 插件失败：{e}"))
}

pub fn disconnect_opencode(plugin_path: &Path) -> Result<(), String> {
    if !plugin_path.exists() {
        return Ok(());
    }
    let raw =
        fs::read_to_string(plugin_path).map_err(|e| format!("读取 OpenCode 插件失败：{e}"))?;
    if !raw.contains(OPENCODE_MARKER) {
        return Ok(());
    }
    fs::remove_file(plugin_path).map_err(|e| format!("移除 OpenCode 插件失败：{e}"))
}
