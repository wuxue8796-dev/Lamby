# 羊小隅 · Lamby

<p align="center">
  <strong>简体中文</strong> · <a href="./README_EN.md">English</a> · <a href="./CHANGELOG.md">更新日志</a> · <a href="https://github.com/wuxue8796-dev/Lamby/releases">下载安装包</a>
</p>

> **在一角，伴你每一天。**  
> A local-first, low-distraction desktop companion pet built with **Tauri 2 + Rust + React + SQLite** — **5.9 MB DMG / 10.22 MiB App**, typing reaction, focus timer with break protection, and real-time **AI Agent task-completion bubbles** (Claude Code / Codex / Gemini / Herdr / CLI).

[![CI](https://github.com/wuxue8796-dev/Lamby/actions/workflows/ci.yml/badge.svg)](https://github.com/wuxue8796-dev/Lamby/actions/workflows/ci.yml)
[![macOS DMG](https://img.shields.io/badge/macOS%20DMG-5.9%20MB-6F8F76.svg)](https://github.com/wuxue8796-dev/Lamby/releases)
[![App Size](https://img.shields.io/badge/App%20Bundle-10.22%20MiB-5D7A63.svg)](https://github.com/wuxue8796-dev/Lamby/releases)
[![Windows Installer](https://img.shields.io/badge/Windows%20Setup-3.8%20MB-6F8F76.svg)](https://github.com/wuxue8796-dev/Lamby/releases)
[![Zero Telemetry](https://img.shields.io/badge/Network%20Telemetry-0%20Requests-2C2E2C.svg)](#隐私与-macos-权限说明)
[![Auditable Keyboard](https://img.shields.io/badge/keyboard.rs-220%20Lines%20Auditable-E5B25D.svg)](./src-tauri/src/keyboard.rs)
[![Tests](https://img.shields.io/badge/Automated%20Tests-114%20Passing-6F8F76.svg)](#测试与打包)
[![License: GPL v3](https://img.shields.io/badge/Code%20License-GPLv3-6F8F76.svg)](./LICENSE)
[![Art License: All Rights Reserved](https://img.shields.io/badge/Artwork%20%26%20Brand-All%20Rights%20Reserved-E5B25D.svg)](./ART_LICENSE.md)
[![Tech](https://img.shields.io/badge/Stack-Tauri%202%20%7C%20Rust%20%7C%20React%2019%20%7C%20SQLite-2C2E2C.svg)](#技术栈与目录结构)
[![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows-6B706B.svg)](#安装与运行)
[![LINUX DO](https://img.shields.io/badge/Community-LINUX%20DO-2C2E2C.svg)](https://linux.do/)

<p align="center">
  <img src="./docs/demo.gif" alt="羊小隅 Lamby 桌面陪伴、待办专注、全屏休息遮罩与 AI Agent 冒泡提醒演示" width="900" />
</p>
<p align="center">
  <sub>桌角陪伴与双形态切换（敲键盘小羊 / 像素羊宝宝 / 待办胶囊） · 任务级与一键快速专注 · 全屏柔光休息遮罩 · Claude Code / Codex / Gemini / Herdr 冒泡提醒</sub>
</p>

### 实测轻量与隐私数据一览

| 指标维度 | 羊小隅 · Lamby（实测） | 常见 Electron 桌宠 / 效率软件 | 说明与可验证依据 |
| :--- | :--- | :--- | :--- |
| **macOS 安装包 / 解压体积** | **5.9 MB** DMG / **10.22 MiB** `.app` | 80–150 MB DMG / 150–300+ MiB `.app` | 原生 Tauri 2 + Rust（LTO + `opt-level="s"` + `strip`），约同类体积 1/15 |
| **Windows 安装包体积** | **3.8 MB** NSIS `.exe` | 70–140 MB | 复用系统 WebView2，不捆绑 Chromium 内核 |
| **前端资源体积（gzip）** | **~110 KB**（JS 100 KB + CSS 9 KB） | 数 MB 起步 | React 19 + 原生 CSS，零重型 UI 框架 |
| **联网请求 / 遥测上报** | **0 次请求 / 0 账号 / 0 埋点** | 普遍需登录、云同步或含统计 SDK | `Cargo.toml` 零 HTTP 依赖，CSP 锁死本地 `ipc:`，单文件 SQLite WAL 存储 |
| **跨应用打字权限审计** | 仅 **[220 行纯 Rust](./src-tauri/src/keyboard.rs)** | 闭源黑盒或复杂原生桥接 | 默认关闭，按需开启；仅发敲击脉冲，不读取键位字符、不碰剪贴板 |
| **自动化验证覆盖** | **114 项**（55 前端 + 59 Rust） | — | 含跨天专注、主线程断言守卫、自动会议免打扰、离开工位顺延、贴边半隐、Hook 无损读写与架构守卫 |

> [!NOTE]
> **持续打磨中**：羊小隅目前仍处于早期迭代阶段，还有不少交互细节、窗口动效与跨平台体验正在陆续优化，项目会持续更新。使用中遇到任何问题或有顺手的建议，欢迎随时提 [Issue](https://github.com/wuxue8796-dev/Lamby/issues) 交流。

---

## 为什么做 Lamby？

写代码或做日常工作时，常常同时开着待办软件、番茄钟、喝水提醒，还要频繁切窗口看后台跑着的 **Claude Code / Codex / Gemini / Herdr** Agent 有没有干完活或卡在审批弹窗。

**羊小隅（Lamby）**把这些日常节奏收进桌角一只安静的小羊里：
- **极致轻量、纯本地零上报**：macOS 安装包仅 **5.9 MB**（`.app` 仅 **10.22 MiB**），Windows 仅 **3.8 MB**；数据全部存在本机 SQLite，无需注册账号，不上传任何隐私。
- **220 行源码可审计权限**：支持跨应用敲键盘互动，[keyboard.rs](./src-tauri/src/keyboard.rs) 仅 220 行完全公开，**只传递敲击脉冲，不读取或记录任何输入字符**。
- **低打扰且可按需裁剪**：柔和鼠尾草绿与奶白色配色，专注时用「极简小沙漏 + 悬停约剩分钟」替代焦虑跳秒；内置会议/投屏免打扰，且固定计划、英文词库、节日与纪念均可在设置页按需显隐。

---

## 核心功能

### 1. 桌角陪伴与双形态形象
- **两套形象随时切换**：「敲键盘小羊」与「像素羊宝宝」共用同一套待办与统计数据。
- **独立桌宠 / 待办胶囊**：平时缩在屏幕一角，点击展开面板、按住任意拖动、右键快速进设置；支持原生零依赖开机自启。
- **打字联动**：窗口内输入自动跟着左右敲键盘；在 macOS 授予「输入监控」权限后，在任意应用打字都会联动（默认关闭，按需开启）。

### 2. AI Agent 任务完成与审批冒泡提醒
- **四大生态一键接入**：设置页支持一键无损接入 **Claude Code**（`Stop` 完成 + `Notification` 等待确认）、**Codex**、**Gemini (Antigravity)**，并自动监听运行中的 **Herdr** 终端 Agent 状态。
- **绿/黄双态对称与紧急穿透**：任务完成以柔和鼠尾草绿气泡提示，等待审批以暖黄气泡优先穿透喝水提醒；多条通知支持 `‹ 1/N ›` 翻页与「全部已读」，面板头部 `🫧` 保留最近 30 条 AI 动态历史。
- **通用命令行触发**：内置 `lamby-notify` 辅助脚本，任意脚本、CI 或其他 AI 工具均可一行命令弹出小羊气泡：
  ```bash
  lamby-notify --source cli --title "构建已完成" --body "所有测试通过"
  ```
- **直达分屏**：Herdr 触发的完成/等待确认气泡，点击「去看看」直接切回对应终端窗格。

### 3. 专注计时、休息保护与会议免打扰
- **无任务一键快速专注 & 后台精准计时**：支持待办与托盘一键「⚡ 快速专注」；计时由 Rust 后端驱动，收起面板不中断，休眠自动暂停保留进度，跨天按本地日历日期拆分统计。
- **任务级专注配置**：可为单个任务设置独立专注时长、休息时长及结束动作。
- **防久坐强提醒**：专注结束支持「仅提醒 / 全屏柔光休息遮罩（支持长按 3 秒紧急退出）/ 强制系统锁屏」，触发前提供 10 秒卡内倒数与「延后 5 分钟」；可选离线 WebAudio 轻柔提示音。
- **会议 / 投屏免打扰 & 喝水提醒**：支持一键静音 1 小时（到期自动复位）或持续免打扰，期间暂停喝水弹窗、提示音与系统横幅；喝水提醒支持自定义间隔、生效时段、仅工作日与专注期间自动顺延。

### 4. 可按需开启的轻量日常模块
- **自用模块按需显隐**：可在 `⚙ 设置 → 模块与数据` 随时开关「固定计划」「英文词库」「节日与纪念」，关闭仅隐藏入口保持首屏极简，本地 SQLite 数据完整保留。
- **待办与阴历/阳历纪念日**：今天 / 本周 / 节日与纪念 / 待安排 / 已完成视图，支持阳历与阴历（农历）年度纪念日及提前提醒，今日回顾支持一键复制打卡小结。
- **固定计划（Routines）**：按星期重复的习惯模板，卡片支持左侧圆圈一步打卡，单日可跳过或调时，暂停计划不丢失历史。
- **英文词库与间隔复习**：支持单词/短语收录、批量导入、翻卡快捷键复习（`Space` 揭晓 / `1-3` 自评 / `R` 朗读）与系统离线语音朗读（macOS `say` / Windows `System.Speech`）。
- **JSON 备份与幂等合并**：支持导出备份与跨设备增量合并，数据库升级前自动做在线快照备份。

---

## 隐私与 macOS 权限说明

- **本地数据目录**：
  - macOS：`~/Library/Application Support/com.lamby.desktop/lamby.sqlite3`
  - Windows：`%APPDATA%\com.lamby.desktop\lamby.sqlite3`
- **输入监控权限（可选，默认关闭）**：仅用于跨应用敲键盘动画，源码见 [keyboard.rs](./src-tauri/src/keyboard.rs)，不读取按键字符、不记录剪贴板、不联网。未授权时全部待办、专注、提醒功能均可正常使用。
- **未公证安装包首次打开（macOS）**：若从 Release 下载的是本机临时签名包（未含 Apple Developer 公证），首次打开如遇系统拦截，请在终端执行：
  ```bash
  xattr -cr /Applications/Lamby.app
  ```
  > 注：若重新安装临时签名的新版本后跨应用打字失效，请在「系统设置 → 隐私与安全性 → 输入监控」中先选中 Lamby 点「-」移除再重新添加，并重启应用。

---

## 安装与运行

### 直接下载安装包（推荐）
前往 **[GitHub Releases](https://github.com/wuxue8796-dev/Lamby/releases)** 下载最新安装包：
- **macOS（Apple Silicon / M1–M4）**：`Lamby-<版本>-macOS-arm64.dmg`
- **macOS（Intel）**：`Lamby-<版本>-macOS-x64.dmg`
- **Windows（64 位）**：`Lamby-<版本>-Windows-x64-setup.exe`

### 从源码构建

#### 环境要求
- Node.js 22+ & `pnpm`
- Rust stable toolchain & [Tauri 2 前置依赖](https://v2.tauri.app/start/prerequisites/)

### 本地开发

```bash
pnpm install
pnpm desktop
```

仅预览前端外观（只读模式，不连接数据库）：

```bash
pnpm dev
# 访问 http://127.0.0.1:1420/?preview=1
```

### 测试与打包

```bash
# 类型检查与 ESLint
pnpm check

# 前端单元测试与架构守卫
pnpm test

# 前端生产构建
pnpm build

# Rust 核心业务与集成测试
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features

# macOS 应用构建、签名与 DMG 安装包（产物输出至 outputs/）
pnpm package

# Windows NSIS 安装包（需配置 cargo-xwin 或在 Windows 原生环境运行）
pnpm package:win
```

---

## 技术栈与目录结构

- **框架**：Tauri 2 + Rust + React 19 + TypeScript + Vite + 原生 CSS
- **存储**：SQLite（`rusqlite` bundled，WAL 模式 + 迁移前在线备份）

```text
Lamby/
├── .github/                  # Issue / PR 模板、CI 与自动发版工作流
├── docs/                     # 项目演示动图与文档资源
├── public/pets/              # 小羊形象素材（受 ART_LICENSE.md 保护）
├── scripts/                  # macOS 签名与 DMG 打包脚本
├── src/                      # React 前端界面与共享模块
│   ├── components/           # Pet / FocusBar / TaskPanel / RoutinePanel / VocabularyPanel / SettingsPanel / BreakOverlay
│   └── lib/                  # api.ts（唯一桌面调用入口）/ format.ts / useTypingReaction.ts / types.ts
├── src-tauri/                # Rust 原生后端
│   ├── capabilities/         # Tauri 权限声明
│   ├── icons/                # 应用与托盘图标（受 ART_LICENSE.md 保护）
│   ├── migrations/           # 数据库迁移脚本
│   ├── src/                  # desktop / store / routines / vocabulary / features / integrations / lunar / keyboard
│   └── tests/                # Rust 集成测试
├── tests/                    # Vitest 前端测试与架构守卫
├── AGENTS.md                 # 单一取值入口清单与工程约束
├── ART_LICENSE.md            # 美术素材与品牌版权声明
├── CHANGELOG.md              # 版本更新日志
├── CONTRIBUTING.md           # 贡献指南
├── LICENSE                   # GNU GPL v3.0
└── README_EN.md              # 英文说明文档
```

---

## 许可协议与版权边界

本项目采用**代码与美术/品牌分层授权**：

| 内容 | 许可方式 | 说明 |
| :--- | :--- | :--- |
| 程序源代码 | **[GNU GPL v3.0](./LICENSE)** | 可自由学习、修改、二次分发；任何衍生分发版本必须同样以 GPL-3.0 开源 |
| 小羊美术素材与「羊小隅 / Lamby」品牌 | **[All Rights Reserved](./ART_LICENSE.md)** | 仅限本项目学习与非商业个人构建使用，未经书面授权不得用于其他项目、周边或商用上架 |

---

## 维护与持续更新

本项目以个人日常自用体验驱动，目前仍有不少交互细节与跨平台体验在持续打磨中，会随日常使用持续迭代更新（新版本通过 [GitHub Releases](https://github.com/wuxue8796-dev/Lamby/releases) 自动发布）。非常欢迎提交 Bug 反馈、体验建议、跨平台修复与新 AI 工具 Hook 适配 PR（详见 [CONTRIBUTING.md](./CONTRIBUTING.md)），但不会为迎合所有重度需求而牺牲轻量化和克制感。

同时感谢开源技术社区 [LINUX DO](https://linux.do/) 的交流与支持。
