#!/usr/bin/env python3
# 2026-12-01：羊小隅通用任务通知脚本（跨电脑自定位 Socket，提取摘要与项目上下文，短超时不阻塞上游任务）。
# 2026-12-14：自动推断来源终端/IDE 应用名（appName），支持非 Herdr 气泡一键唤起对应窗口。
# 2026-12-15：新增 --cwd 采集（项目级精准跳窗）、Cursor/OpenCode 默认标题与 --cmd 极简 CLI 控制联动。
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

def detect_host_app() -> str:
    bundle = os.environ.get("__CFBundleIdentifier", "").strip().lower()
    bundle_map = {
        "com.mitchellh.ghostty": "Ghostty",
        "com.googlecode.iterm2": "iTerm",
        "dev.warp.warp-stable": "Warp",
        "com.apple.terminal": "Terminal",
        "com.microsoft.vscode": "Visual Studio Code",
        "com.todesktop.230313mzl4w4u92": "Cursor",
        "com.exafunction.windsurf": "Windsurf",
        "dev.zed.zed": "Zed",
        "com.github.wez.wezterm": "WezTerm",
        "net.kovidgoyal.kitty": "kitty",
        "org.alacritty": "Alacritty",
    }
    if bundle in bundle_map:
        return bundle_map[bundle]
    term_prog = (os.environ.get("TERM_PROGRAM") or os.environ.get("LC_TERMINAL") or "").strip().lower()
    term_map = {
        "ghostty": "Ghostty",
        "iterm.app": "iTerm",
        "iterm2": "iTerm",
        "warpterminal": "Warp",
        "apple_terminal": "Terminal",
        "vscode": "Visual Studio Code",
        "cursor": "Cursor",
        "windsurf": "Windsurf",
        "zed": "Zed",
        "wezterm": "WezTerm",
        "kitty": "kitty",
        "alacritty": "Alacritty",
    }
    if term_prog in term_map:
        return term_map[term_prog]
    if os.environ.get("WT_SESSION"):
        return "WindowsTerminal"
    return ""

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
    app_name = ""
    cwd_arg = ""
    cmd_action = ""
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
        elif arg == "--app" and i + 1 < len(args):
            app_name = args[i + 1]
            i += 2
        elif arg == "--cwd" and i + 1 < len(args):
            cwd_arg = args[i + 1]
            i += 2
        elif arg == "--cmd" and i + 1 < len(args):
            cmd_action = args[i + 1]
            i += 2
        elif arg == "--chain-codex":
            chain_codex = True
            i += 1
        else:
            passthrough.append(arg)
            i += 1

    if cmd_action.strip():
        payload = {"cmd": truncate(cmd_action.strip(), 48)}
        if sock_path.exists() and hasattr(socket, "AF_UNIX"):
            try:
                with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
                    s.settimeout(0.35)
                    s.connect(str(sock_path))
                    s.sendall((json.dumps(payload, ensure_ascii=False) + "\n").encode("utf-8"))
                return 0
            except Exception:
                return 0
        ep_file = app_dir / "notify-endpoint.json"
        if ep_file.is_file():
            try:
                ep = json.loads(ep_file.read_text(encoding="utf-8"))
                port = int(ep.get("port") or 0)
                token = str(ep.get("token") or "")
                if port > 0 and token:
                    payload["token"] = token
                    with socket.create_connection(("127.0.0.1", port), timeout=0.35) as s:
                        s.sendall((json.dumps(payload, ensure_ascii=False) + "\n").encode("utf-8"))
            except Exception:
                pass
        return 0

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
        elif source == "cursor":
            if status == "working":
                title = "Cursor 正在处理"
            elif status == "blocked":
                title = "Cursor 等待你的确认"
            else:
                title = "Cursor 任务已完成"
        elif source == "opencode":
            if status == "working":
                title = "OpenCode 正在处理"
            elif status == "blocked":
                title = "OpenCode 等待你的确认"
            else:
                title = "OpenCode 任务已完成"
        elif source == "claude":
            if status == "working":
                title = "Claude 正在处理"
            elif status == "blocked":
                title = "Claude 等待你的确认"
            else:
                title = "Claude 任务已完成"
        else:
            title = "任务已完成"

    ws_roots = meta.get("workspace_roots")
    first_ws = ws_roots[0] if isinstance(ws_roots, list) and ws_roots and isinstance(ws_roots[0], str) else ""
    cwd = str(cwd_arg or meta.get("cwd") or first_ws or "").strip()
    if not cwd:
        try:
            cwd = os.getcwd()
        except Exception:
            cwd = ""
    if not body and status != "working":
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
    eff_app = app_name.strip() or detect_host_app()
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
        "appName": truncate(eff_app, 48) or None,
        "cwd": truncate(cwd, 260) or None,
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
