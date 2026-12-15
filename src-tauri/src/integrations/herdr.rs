// 2026-12-14：从 integrations.rs 拆出 Herdr 状态解析、动态退避、hc 富化、提醒队列收敛与完成去重器。
use super::{
    find_executable, AgentActivity, ExternalAlert, HerdrAgentState, WorkingAgent, MAX_ALERTS,
};
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use uuid::Uuid;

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
// 2026-12-15：同步生成 working_items 供多 Agent「进行中」微看板展示与一键跳窗。
pub fn summarize_herdr_working(current: &[HerdrAgentState]) -> AgentActivity {
    summarize_herdr_working_with_starts(current, &HashMap::new(), 0)
}

pub fn summarize_herdr_working_with_starts(
    current: &[HerdrAgentState],
    started_map: &HashMap<String, u64>,
    now_ms: u64,
) -> AgentActivity {
    let mut working_count = 0usize;
    let mut working_apps = Vec::new();
    let mut working_items = Vec::new();
    for item in current {
        if item.status == "working" {
            working_count += 1;
            let label = display_app(&item.app).to_string();
            if !working_apps.contains(&label) {
                working_apps.push(label.clone());
            }
            let project = if !item.space_name.trim().is_empty() {
                item.space_name.trim().to_string()
            } else if !is_generic_tab_name(&item.tab_name) {
                item.tab_name.trim().to_string()
            } else {
                "Herdr".to_string()
            };
            let title = item
                .name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| format!("{label} · {}", item.terminal));
            working_items.push(WorkingAgent {
                id: format!("herdr:{}", item.terminal),
                source: item.app.to_lowercase(),
                app: label,
                project,
                title,
                started_at_ms: started_map.get(&item.terminal).copied().unwrap_or(now_ms),
                terminal_id: Some(item.terminal.clone()),
                app_name: Some("Herdr".to_string()),
                cwd: None,
            });
        }
    }
    AgentActivity {
        working_count,
        working_apps,
        working_items,
    }
}

// 2026-12-14：按 Herdr 运行态与 Agent 活跃度动态计算轮询间隔（活跃 2s、刚空闲 3s、持续空闲/未运行 6-8s），大幅减少空转子进程开销。
pub fn next_herdr_poll_secs(
    enabled: bool,
    sock_exists: bool,
    has_active_agents: bool,
    consecutive_idle_polls: u32,
) -> u64 {
    if !enabled || !sock_exists {
        return 8;
    }
    if has_active_agents {
        return 2;
    }
    if consecutive_idle_polls < 2 {
        3
    } else if consecutive_idle_polls < 5 {
        6
    } else {
        8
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
    if let Some(dir) = hc_cwd.map(str::trim).filter(|s| !s.is_empty()) {
        alert.cwd = Some(dir.to_string());
    }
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
                app_name: Some("Herdr".into()),
                cwd: None,
                duration_secs: None,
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
                app_name: Some("Herdr".into()),
                cwd: None,
                duration_secs: None,
                created_at: now_rfc3339.to_string(),
            });
        }
        next_map.insert(item.terminal.clone(), item.status.clone());
    }
    *prev = next_map;
    alerts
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

    pub fn record_hook_done(&mut self, tid: &str, now_ms: u64) -> bool {
        self.prune(now_ms);
        let suppress_os = self
            .entries
            .get(tid)
            .is_some_and(|(ts, from_hook)| !*from_hook && now_ms.saturating_sub(*ts) <= Self::WINDOW_MS);
        self.entries.insert(tid.to_string(), (now_ms, true));
        suppress_os
    }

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
