# 羊小隅 · Lamby

<p align="center">
  <strong>简体中文</strong> · <a href="./README_EN.md">English</a> · <a href="./CHANGELOG.md">更新日志</a> · <a href="https://github.com/wuxue8796-dev/Lamby/releases">下载安装包</a>
</p>

> **在一角，伴你每一天。**  
> A local-first, low-distraction desktop companion pet built with **Tauri 2 + Rust + React + SQLite** — typing reaction, focus timer with break protection, and real-time **AI Agent task-completion bubbles** (Herdr / Codex / Gemini / CLI).

[![CI](https://github.com/wuxue8796-dev/Lamby/actions/workflows/ci.yml/badge.svg)](https://github.com/wuxue8796-dev/Lamby/actions/workflows/ci.yml)
[![License: GPL v3](https://img.shields.io/badge/Code%20License-GPLv3-6F8F76.svg)](./LICENSE)
[![Art License: All Rights Reserved](https://img.shields.io/badge/Artwork%20%26%20Brand-All%20Rights%20Reserved-E5B25D.svg)](./ART_LICENSE.md)
[![Tech](https://img.shields.io/badge/Stack-Tauri%202%20%7C%20Rust%20%7C%20React%2019%20%7C%20SQLite-2C2E2C.svg)](#技术栈与目录结构)
[![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows-6B706B.svg)](#安装与运行)
[![LINUX DO](https://img.shields.io/badge/Community-LINUX%20DO-2C2E2C.svg)](https://linux.do/)

<p align="center">
  <img src="./docs/demo.gif" alt="羊小隅 Lamby 桌面陪伴、待办专注、全屏休息遮罩与 AI Agent 冒泡提醒演示" width="900" />
</p>
<p align="center">
  <sub>桌角陪伴与双形态切换（敲键盘小羊 / 像素羊宝宝 / 待办胶囊） · 任务级专注与 10 秒倒数 · 全屏柔光休息遮罩 · Codex / Gemini 任务完成冒泡提醒</sub>
</p>

> [!NOTE]
> **持续打磨中**：羊小隅目前仍处于早期迭代阶段，还有不少交互细节、窗口动效与跨平台体验正在陆续优化，项目会持续更新。使用中遇到任何问题或有顺手的建议，欢迎随时提 [Issue](https://github.com/wuxue8796-dev/Lamby/issues) 交流。

---

## 为什么做 Lamby？

写代码或做日常工作时，常常同时开着待办软件、番茄钟、喝水提醒，还要频繁切窗口看后台跑着的 Codex / Gemini / Claude Agent 有没有干完活。

**羊小隅（Lamby）**把这些日常节奏收进桌角一只安静的小羊里：
- **纯本地、零上报**：所有数据存在本机 SQLite，无需注册账号，不上传任何隐私。
- **可审计权限**：支持跨应用敲键盘互动，源码完全公开，**只传递敲击脉冲，不读取或记录任何输入字符**。
- **低打扰陪伴**：柔和鼠尾草绿与奶白色配色，专注时用「极简小沙漏 + 悬停约剩分钟」替代焦虑跳秒。

---

## 核心功能

### 1. 桌角陪伴与双形态形象
- **两套形象随时切换**：「敲键盘小羊」与「像素羊宝宝」共用同一套待办与统计数据。
- **独立桌宠 / 待办胶囊**：平时缩在屏幕一角，点击展开面板、按住任意拖动、右键快速进设置。
- **打字联动**：窗口内输入自动跟着左右敲键盘；在 macOS 授予「输入监控」权限后，在任意应用打字都会联动（默认关闭，按需开启）。

### 2. AI Agent 任务完成冒泡提醒
- **一键接入**：设置页支持一键接入 **Codex**、**Gemini (Antigravity)**，并自动监听运行中的 **Herdr** 终端 Agent 状态。
- **通用命令行触发**：内置 `lamby-notify` 辅助脚本，任意脚本、CI 或其他 AI 工具（如 Claude Code）均可一行命令弹出小羊气泡：
  ```bash
  lamby-notify --source cli --title "构建已完成" --body "所有测试通过"
  ```
- **直达分屏**：Herdr 触发的完成/等待确认气泡，点击「去看看」直接切回对应终端窗格。

### 3. 专注计时与休息保护
- **后台精准计时**：计时由 Rust 后端驱动，收起面板不中断；电脑休眠/中断后自动暂停保留进度，跨天专注按本地日历日期拆分统计。
- **任务级专注配置**：可为单个任务设置独立专注时长、休息时长及结束动作。
- **防久坐强提醒**：专注结束支持「仅提醒 / 全屏柔光休息遮罩（支持长按 3 秒紧急退出）/ 强制系统锁屏」，触发前提供 10 秒倒数与「延后 5 分钟」。
- **喝水提醒**：自定义间隔、生效时段、仅工作日、专注期间自动顺延。

### 4. 轻量日常节奏管理
- **待办与阴历/阳历纪念日**：今天 / 本周 / 节日与纪念 / 待安排 / 已完成视图，支持阳历与阴历（农历）年度纪念日及提前提醒。
- **固定计划（Routines）**：按星期重复的习惯模板与单日打卡/跳过记录，暂停计划不丢失历史。
- **英文词库与间隔复习**：支持单词/短语收录、批量导入、翻卡自评与系统离线语音朗读（macOS `say` / Windows `System.Speech`）。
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
