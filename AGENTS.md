# Lamby 开发约定

更新日期：2026-12-07。

## 产品与技术
- 沿用柔和鼠尾草绿与奶白色系、克制布局与现有小羊素材。
- 两套形象（像素羊、敲键盘羊）必须保留，可在设置中切换；切换后共用同一份任务与记录。
- 技术栈：Tauri 2、React、TypeScript、Vite、SQLite；样式沿用原生 CSS，不引入重型 UI 框架。
- 当前先在 macOS 开发验收；跨平台可用性须在各自系统实测后报告。
- **产品原型同步约束（2026-12-03 新增）**：每一次 UI/UX、交互流程或产品功能更新，必须同步记录并可视化体现在根目录 `prototype.html` 中（包含可点击交互原型模块与版本 UI/UX 更新时间轴），确保随时可用浏览器直接打开查看最新产品原型与演进历史。

## 目录与开源规范
- src/：前端界面、共享格式化、唯一桌面调用入口；src-tauri/：原生窗口、共享业务与持久化；tests/：界面和架构守卫测试。
- scripts/：本机签名与 macOS DMG 打包脚本，不接触用户业务数据。
- public/pets/：小羊素材，按既有文件名引用（受 ART_LICENSE.md 版权保护，与代码 GPL-3.0 分离）。
- .github/：Issue/PR 模板与 CI 流水线。
- outputs/、work/、.knowledge/、根目录历史原型草稿与重复原图通过 `.gitignore` 忽略，不提交到公开仓库；严禁自动删除任何本地文件，清理需列出路径交用户处理。
- 公开仓库（含测试夹具）禁止出现真实用户名路径、公司项目名或个人敏感记录。
- 阅读忽略 node_modules、dist、build、target、.git；只通过构建工具使用依赖。

## 单一取值入口清单
| 语义 | 入口 |
| --- | --- |
| 普通任务与日期视图 | src-tauri/src/store.rs |
| 固定计划、版本、每日实例 | src-tauri/src/routines.rs |
| 词条归一化、复习间隔与进度 | src-tauri/src/vocabulary.rs |
| 扩展备份合并与提醒队列 | src-tauri/src/features.rs |
| 外部任务提醒、路径探测与钩子接入（Herdr/Codex/Gemini/Claude/CLI） | src-tauri/src/integrations.rs |
| 系统无感传感（零权限离开工位检测、自动会议/演示免打扰状态机） | src-tauri/src/presence.rs |
| 零权限全局快捷键（macOS Carbon / Windows RegisterHotKey） | src-tauri/src/hotkeys.rs |
| 开机自启配置（LaunchAgents / Windows 启动项） | src-tauri/src/autostart.rs |
| 专注时长、快速专注、免打扰、提醒时间、每日统计 | src-tauri/src/store.rs |
| 应用设置、模块显隐、引导状态与形象偏好 | src-tauri/src/store.rs |
| 前端桌面数据调用 | src/lib/api.ts |
| 时间、日期的显示格式（支持中英文） | src/lib/format.ts |
| 中英文双语国际化文案（zh / en） | src/lib/i18n.ts |
| 极简单色细线 SVG 图标 | src/components/Icons.tsx |
| 克制提示音与零体积程序化专注白噪音合成（WebAudio，离线零依赖） | src/lib/sound.ts |
| 小羊形象、状态素材与 Agent 三态微动效 | src/components/Pet.tsx |
| 窗口内与跨应用敲击动画与连击热度 | src/lib/useTypingReaction.ts |
| 交互式产品原型与 UI/UX 演进记录 | prototype.html |

## 验证与注释
- 新接口先写测试；日期、重复任务、持久化、暂停计时、提醒去重、免打扰、Claude Code 钩子与快速专注必须有测试。
- 中文代码注释标注日期。修改后运行类型检查、前端测试、构建、Rust 测试及桌面验证。
- 棘手 Bug 记录在 .knowledge/bug_index.md。
- 系统键盘联动仅传递敲击事件，不采集或存储输入内容；权限未开启时仍能使用全部待办功能。

## 2026-12-07 本轮产品与 UX 升级（v0.4 无感体验）
- **自动会议 / 投屏免打扰（零录音权限）**：新增 `src-tauri/src/presence.rs` 系统无感传感单一入口，macOS 通过 CoreAudio 只读硬件状态查询麦克风占用与全屏独占演示，Windows 通过 `SHQueryUserNotificationState` 感知演示/全屏态，自动静默喝水弹窗、提示音与专注结束强制遮罩/锁屏，结束后自动恢复。
- **离开工位无感检测与精准打瞌睡**：通过系统级空闲时间 API（macOS `CGEventSourceSecondsSinceLastEventType` + 锁屏态 / Windows `GetLastInputInfo`，无需输入监控与摄像头权限），并排除看视频/演示防息屏误判；离开超过设定阈值（默认 5 分钟）归来后自动顺延喝水提醒、可选自动暂停专注，同时驱动小羊精准打瞌睡（未开输入监控也不会在其他应用打字时误睡着）。
- **零权限全局快捷键与桌宠贴边半隐（Peek）**：新增 `src-tauri/src/hotkeys.rs` 原生全局快捷键（`⌥⇧L` / `Alt+Shift+L` 展开收起面板、`⌥⇧F` 快速专注/暂停、`⌥⇧D` 会议免打扰）；窗口贴靠屏幕左右边缘且无提醒时，小羊轻柔半隐在屏边探头，鼠标划过、敲键盘或有气泡提醒时自动丝滑探出。
- **零体积 WebAudio 专注白噪音**：在 `src/lib/sound.ts` 扩展纯离线程序化白噪音引擎（细雨 / 暖棕噪 / 暖炉，0 KB 音频资源增量），支持 0–100% 音量调节、仅专注时播放、免打扰与离开工位自动平滑静音，并在专注条提供一键声波开关。
- **产品原型同步**：上述全部交互模块与时间轴同步更新至 `prototype.html` 并纳入架构守卫测试。

## 2026-12-03 本轮产品与 UX 升级
- **AI Agent 伴侣深化**：新增 Claude Code（`~/.claude/settings.json`）无损一键接入与断开（`Stop` 完成 + `Notification` 等待确认）、气泡优先级升级（`blocked` 紧急等待确认优先于喝水提醒）、多条外部提醒支持 `‹ 1/N ›` 翻阅与全部已读、新增外部提醒历史抽屉（保留最近 20 条）。
- **高频桌面体验与防打扰**：新增无任务「⚡ 快速专注」、会议/投屏「免打扰模式（1 小时 / 直到关闭）」、原生零依赖开机自启、可选极轻柔 WebAudio 提示音（免打扰自动静音）。
- **首屏减负与交互重构**：新增首次启动 30 秒轻引导（自动探测已装 AI 工具，老用户数据存在时自动跳过）、设置页拆为 4 分组 Tab 并统一即时自动保存、支持固定计划与英文词库按需显隐、固定计划卡片支持一步打卡、英文复习新增键盘快捷键（`Space` 揭晓 / `1-3` 评分 / `R` 朗读）、今日回顾支持一键复制打卡小结。
- **产品原型持续记录**：所有新增交互与 UI/UX 迭代时间轴同步写入 `prototype.html`，支持浏览器直接打开预览。
