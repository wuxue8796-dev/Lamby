// 2026-12-15：零配置只读 Session 活跃兜底探测（仅检查本机 ~/.claude/projects 与 ~/.codex/sessions 的 .jsonl mtime，不读取任何聊天正文）。
use super::WorkingAgent;
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

const ACTIVE_WINDOW_MS: u64 = 25_000;
const MAX_SCAN_FILES: usize = 80;

fn modified_ms(path: &Path) -> Option<u64> {
    let mtime = fs::metadata(path).ok()?.modified().ok()?;
    let dur = mtime.duration_since(UNIX_EPOCH).ok()?;
    Some(dur.as_millis() as u64)
}

fn scan_jsonl_recent(
    root: &Path,
    depth: usize,
    source: &str,
    app: &str,
    now_ms: u64,
    scanned: &mut usize,
    out: &mut Vec<WorkingAgent>,
) {
    if *scanned >= MAX_SCAN_FILES || !root.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if *scanned >= MAX_SCAN_FILES {
            break;
        }
        let path = entry.path();
        if path.is_dir() {
            if depth > 0 {
                scan_jsonl_recent(&path, depth - 1, source, app, now_ms, scanned, out);
            }
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        *scanned += 1;
        let Some(mtime_ms) = modified_ms(&path) else {
            continue;
        };
        if now_ms.saturating_sub(mtime_ms) > ACTIVE_WINDOW_MS {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("session")
            .to_string();
        let parent_name = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .trim();
        let project = if source == "claude" && !parent_name.is_empty() && parent_name != "projects"
        {
            parent_name
                .rsplit('-')
                .find(|seg| !seg.is_empty())
                .unwrap_or(parent_name)
                .to_string()
        } else {
            "本地会话".to_string()
        };
        out.push(WorkingAgent {
            id: format!("passive:{source}:{stem}"),
            source: source.to_string(),
            app: app.to_string(),
            project,
            title: format!("{app} 活跃中（只读探测）"),
            started_at_ms: mtime_ms,
            terminal_id: None,
            app_name: None,
            cwd: None,
        });
    }
}

pub fn probe_passive_sessions(home: &Path, now_ms: u64) -> Vec<WorkingAgent> {
    let mut out = Vec::new();
    let mut scanned = 0usize;
    scan_jsonl_recent(
        &home.join(".claude/projects"),
        2,
        "claude",
        "Claude",
        now_ms,
        &mut scanned,
        &mut out,
    );
    let mut codex_scanned = 0usize;
    scan_jsonl_recent(
        &home.join(".codex/sessions"),
        4,
        "codex",
        "Codex",
        now_ms,
        &mut codex_scanned,
        &mut out,
    );
    out.truncate(8);
    out
}

#[cfg(test)]
mod tests {
    use super::probe_passive_sessions;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    // 2026-12-15：校验只读 Session 探测仅依赖 mtime，能感知近期写入的 Claude/Codex 会话文件。
    #[test]
    fn passive_session_probe_detects_recently_modified_jsonl() {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let root = std::env::temp_dir().join(format!("lamby-passive-{now_ms}"));
        let proj = root.join(".claude/projects/-Users-demo-MyApp");
        fs::create_dir_all(&proj).unwrap();
        fs::write(proj.join("abc123.jsonl"), "{}\n").unwrap();

        let items = probe_passive_sessions(&root, now_ms + 500);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].source, "claude");
        assert_eq!(items[0].project, "MyApp");

        // 超过活跃窗口后不再视为进行中
        let expired = probe_passive_sessions(&root, now_ms + 60_000);
        assert!(expired.is_empty());

        let _ = fs::remove_dir_all(&root);
    }
}
