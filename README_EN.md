# Lamby (羊小隅)

<p align="center">
  <a href="./README.md">简体中文</a> · <strong>English</strong> · <a href="./CHANGELOG.md">Changelog</a> · <a href="https://github.com/wuxue8796-dev/Lamby/releases">Releases</a>
</p>

> **Quietly by your side, in the corner of your screen.**  
> A local-first, low-distraction desktop companion pet built with **Tauri 2 + Rust + React + SQLite** — **5.9 MB DMG / 10.22 MiB App**, typing reaction, focus timer with break protection, and real-time **AI Agent bubbles** (Claude Code / Codex / Gemini / Herdr / CLI).

[![CI](https://github.com/wuxue8796-dev/Lamby/actions/workflows/ci.yml/badge.svg)](https://github.com/wuxue8796-dev/Lamby/actions/workflows/ci.yml)
[![macOS DMG](https://img.shields.io/badge/macOS%20DMG-5.9%20MB-6F8F76.svg)](https://github.com/wuxue8796-dev/Lamby/releases)
[![App Size](https://img.shields.io/badge/App%20Bundle-10.22%20MiB-5D7A63.svg)](https://github.com/wuxue8796-dev/Lamby/releases)
[![Windows Installer](https://img.shields.io/badge/Windows%20Setup-3.8%20MB-6F8F76.svg)](https://github.com/wuxue8796-dev/Lamby/releases)
[![Zero Telemetry](https://img.shields.io/badge/Network%20Telemetry-0%20Requests-2C2E2C.svg)](#privacy--macos-permissions)
[![Auditable Keyboard](https://img.shields.io/badge/keyboard.rs-220%20Lines%20Auditable-E5B25D.svg)](./src-tauri/src/keyboard.rs)
[![Tests](https://img.shields.io/badge/Automated%20Tests-114%20Passing-6F8F76.svg)](#installation--development)
[![License: GPL v3](https://img.shields.io/badge/Code%20License-GPLv3-6F8F76.svg)](./LICENSE)
[![Art License: All Rights Reserved](https://img.shields.io/badge/Artwork%20%26%20Brand-All%20Rights%20Reserved-E5B25D.svg)](./ART_LICENSE.md)
[![Tech](https://img.shields.io/badge/Stack-Tauri%202%20%7C%20Rust%20%7C%20React%2019%20%7C%20SQLite-2C2E2C.svg)](#tech-stack--project-structure)
[![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows-6B706B.svg)](#installation--development)
[![LINUX DO](https://img.shields.io/badge/Community-LINUX%20DO-2C2E2C.svg)](https://linux.do/)

<p align="center">
  <img src="./docs/demo.gif" alt="Lamby desktop companion, focus timer, full-screen break overlay, and AI Agent completion bubbles demo" width="900" />
</p>
<p align="center">
  <sub>Corner companion with switchable skins (Typing Sheep / Pixel Sheep / Compact Capsule) · Per-task & one-click quick focus · Full-screen soft break overlay · Claude Code / Codex / Gemini / Herdr bubbles</sub>
</p>

### Measured Footprint & Privacy Specs

| Metric | Lamby (Measured) | Typical Electron Companion / Productivity Apps | Verification |
| :--- | :--- | :--- | :--- |
| **macOS DMG / `.app` Bundle** | **5.9 MB** DMG / **10.22 MiB** `.app` | 80–150 MB DMG / 150–300+ MiB `.app` | Native Tauri 2 + Rust (`lto = true`, `opt-level = "s"`, `strip = true`) — ~1/15 the size |
| **Windows Installer** | **3.8 MB** NSIS `.exe` | 70–140 MB | Uses system WebView2, no bundled Chromium |
| **Frontend Assets (gzip)** | **~110 KB** (100 KB JS + 9 KB CSS) | Several MB | React 19 + vanilla CSS, zero heavy UI library |
| **Network & Telemetry** | **0 Requests / 0 Accounts / 0 Tracking** | Usually requires login or analytics SDKs | Zero HTTP crates in `Cargo.toml`; strict local-only CSP; single local SQLite WAL file |
| **Global Typing Audit Surface** | **[220 lines of Rust](./src-tauri/src/keyboard.rs)** | Closed-source or opaque native bridges | Opt-in & off by default; emits keystroke pulse only, never reads characters or clipboard |
| **Automated Test Coverage** | **114 Tests** (55 Frontend + 59 Rust) | — | Covers cross-midnight focus, auto-meeting DND, away detection, edge peek, main-thread AppKit guards, lossless Hook patching, bilingual UI, and architecture guards |

> [!NOTE]
> **Actively Polishing**: Lamby is still in active early development — many UX details, window transitions, and cross-platform touches are continuously being refined, with regular updates on the way. Feel free to open an [Issue](https://github.com/wuxue8796-dev/Lamby/issues) if you run into rough edges or have ideas to share.

---

## Why Lamby?

When coding or doing deep work, it's easy to end up juggling a to-do app, a Pomodoro timer, hydration reminders, and constantly switching terminals to check whether background **Claude Code / Codex / Gemini / Herdr** agents have finished or are waiting for approval.

**Lamby** brings those daily rhythms into a calm little sheep tucked in the corner of your desktop:
- **Ultra-Lightweight & 100% Local-First**: **5.9 MB** macOS DMG (**10.22 MiB** `.app`), **3.8 MB** Windows installer. All data lives in a local SQLite database — zero accounts, zero cloud sync, zero telemetry.
- **220-Line Auditable Permissions**: Optional cross-app typing animation is fully open-source in [keyboard.rs](./src-tauri/src/keyboard.rs) and **only forwards keystroke pulses — it never reads, logs, or transmits typed characters**.
- **Low-Distraction & Modular**: Soft sage-green and cream palette, minimalist hourglass + hover approximate minutes, one-click Meeting DND, and optional hide/show toggles for Routines, Vocabulary, and Anniversaries.

---

## Key Features

### 1. Desktop Companion & Switchable Forms
- **Two Switchable Skins**: Toggle seamlessly between the hand-drawn **Typing Sheep** and **Pixel Sheep** while sharing the same tasks and statistics.
- **Pet / Capsule Mode & Native Autostart**: Stays compact in any corner — click to expand, drag anywhere, right-click for Settings, with zero-dependency OS autostart.
- **Typing Reaction**: Reacts immediately inside the app; with optional macOS Input Monitoring enabled (off by default), taps along as you type in any application.

### 2. Real-Time AI Agent Completion & Approval Bubbles
- **One-Click Lossless Hooks**: Connect **Claude Code** (`Stop` + `Notification` hooks), **Codex**, and **Gemini (Antigravity)** directly in Settings, plus automatic live monitoring for **Herdr** terminal agents.
- **Green/Amber Symmetry & History**: Completed tasks pop in soft sage-green while approval prompts (`blocked`) break through hydration reminders in warm amber; browse queued alerts (`‹ 1/N ›`), mark all read, or review the last 30 alerts anytime.
- **Universal CLI Notifier**: Built-in `lamby-notify` helper lets any script, CI pipeline, or AI tool pop a sheep bubble with one line:
  ```bash
  lamby-notify --source cli --title "Build Succeeded" --body "All tests passed"
  ```
- **Jump Back to Pane**: Click **Go check (去看看)** on Herdr notifications to focus the exact terminal pane.

### 3. Focus Timer, Break Protection & Meeting DND
- **One-Click Quick Focus & Rust Timer**: Start a taskless **Quick Focus** from the panel or tray; Rust keeps time accurately when collapsed, auto-pauses on sleep, and splits cross-midnight sessions by calendar date.
- **Per-Task Focus Overrides**: Configure custom focus duration, break duration, and end-of-session actions per task.
- **Anti-Burnout Safeguards**: Choose between **Reminder only**, **Full-screen soft break overlay** (3-second hold emergency exit), or **System lock screen** — preceded by an inline 10-second countdown with a 5-minute snooze option and optional gentle offline WebAudio chimes.
- **Meeting / Screen-Share DND & Hydration**: Mute hydration bubbles, chimes, and OS banners for 1 hour (auto-resets) or indefinitely with one click.

### 4. Opt-In Daily Rhythm Modules
- **Show Only What You Use**: Toggle **Weekly Routines**, **English Vocabulary**, and **Anniversaries** under **Settings → Modules & Data** (hiding keeps all local SQLite data intact).
- **Tasks & Solar/Lunar Anniversaries**: Today / Week / Celebrations & Anniversaries / Inbox / Done views, with one-click daily summary copy.
- **Weekly Routines**: Weekday habit templates with one-click check-off circles directly on cards, plus skip/reschedule history.
- **English Vocabulary & Spaced Repetition**: Capture words/phrases, batch-paste from spreadsheets (Tab-separated), review with keyboard shortcuts (`Space` reveal, `1–3` grade, `R` pronounce), and offline OS speech.
- **JSON Backup & Idempotent Merge**: Export/import full backups with idempotent cross-device merge and automatic online SQLite snapshots before schema migrations.

---

## Privacy & macOS Permissions

- **Local Database Path**:
  - macOS: `~/Library/Application Support/com.lamby.desktop/lamby.sqlite3`
  - Windows: `%APPDATA%\com.lamby.desktop\lamby.sqlite3`
- **Input Monitoring (Optional, Disabled by Default)**: Used solely for cross-app typing animation (see [keyboard.rs](./src-tauri/src/keyboard.rs)). Never reads key characters, clipboard, or network. Every other feature works without granting this permission.
- **Unsigned / Ad-Hoc macOS Release Builds**: Prebuilt `.dmg` files from GitHub Releases are ad-hoc signed (not Apple Developer notarized). If macOS blocks the first launch, run:
  ```bash
  xattr -cr /Applications/Lamby.app
  ```
  > Note: After upgrading an ad-hoc signed build, if global typing reaction stops responding, remove and re-add Lamby under **System Settings → Privacy & Security → Input Monitoring**, then restart Lamby.

---

## Installation & Development

### Download Prebuilt Installers
Grab the latest installer from **[GitHub Releases](https://github.com/wuxue8796-dev/Lamby/releases)**:
- **macOS (Apple Silicon / M1–M4)**: `Lamby-<version>-macOS-arm64.dmg`
- **macOS (Intel)**: `Lamby-<version>-macOS-x64.dmg`
- **Windows (64-bit)**: `Lamby-<version>-Windows-x64-setup.exe`

### Build from Source

#### Prerequisites
- Node.js 22+ & `pnpm`
- Rust stable toolchain & [Tauri 2 Prerequisites](https://v2.tauri.app/start/prerequisites/)

#### Local Development
```bash
pnpm install
pnpm desktop
```

Read-only browser UI preview (no database required):
```bash
pnpm dev
# Open http://127.0.0.1:1420/?preview=1
```

#### Test & Package
```bash
# Type check & ESLint
pnpm check

# Frontend unit tests & architecture guard
pnpm test

# Frontend production build
pnpm build

# Rust core & integration tests
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features

# macOS app bundle, ad-hoc signing & DMG (outputs to outputs/)
pnpm package

# Windows NSIS installer
pnpm package:win
```

---

## Tech Stack & Project Structure

- **Stack**: Tauri 2 + Rust + React 19 + TypeScript + Vite + Vanilla CSS
- **Storage**: SQLite (`rusqlite` bundled, WAL mode + pre-migration online backup)

```text
Lamby/
├── .github/                  # Issue/PR templates, CI & automated Release workflows
├── docs/                     # Demo GIF and documentation assets
├── public/pets/              # Sheep artwork assets (protected by ART_LICENSE.md)
├── scripts/                  # macOS signing & DMG packaging scripts
├── src/                      # React frontend UI & shared modules
│   ├── components/           # Pet / FocusBar / TaskPanel / RoutinePanel / VocabularyPanel / SettingsPanel / BreakOverlay
│   └── lib/                  # api.ts (single IPC entry) / format.ts / useTypingReaction.ts / types.ts
├── src-tauri/                # Rust native backend
│   ├── capabilities/         # Tauri capability definitions
│   ├── icons/                # App & tray icons (protected by ART_LICENSE.md)
│   ├── migrations/           # SQLite schema migrations
│   ├── src/                  # desktop / store / routines / vocabulary / features / integrations / lunar / keyboard
│   └── tests/                # Rust integration tests
├── tests/                    # Vitest frontend tests & architecture guard
├── AGENTS.md                 # Single-source-of-truth registry & engineering rules
├── ART_LICENSE.md            # Artwork & brand copyright license
├── CHANGELOG.md              # Release history
├── CONTRIBUTING.md           # Contribution guide
├── LICENSE                   # GNU GPL v3.0
└── README.md                 # Chinese README
```

---

## Licensing & Copyright Boundary

Lamby uses a **dual-layer license** separating source code from original artwork and brand identity:

| Scope | License | Summary |
| :--- | :--- | :--- |
| Source Code | **[GNU GPL v3.0](./LICENSE)** | Free to study, modify, and redistribute; derivative distributions must remain open-source under GPL-3.0 |
| Sheep Artwork & "Lamby / 羊小隅" Brand | **[All Rights Reserved](./ART_LICENSE.md)** | Permitted only for personal non-commercial builds of this repo; commercial use, repackaging, or redistribution requires written permission |

---

## Maintenance & Ongoing Updates

Lamby is shaped by daily personal use and is actively evolving — many interaction details and cross-platform refinements are still being polished, with new builds published regularly via [GitHub Releases](https://github.com/wuxue8796-dev/Lamby/releases). Bug reports, UX feedback, cross-platform fixes, and new AI tool hook integrations are warmly welcomed (see [CONTRIBUTING.md](./CONTRIBUTING.md)), while keeping the app intentionally lightweight and calm.
