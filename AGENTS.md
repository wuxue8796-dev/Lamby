# Lamby 开发约定

更新日期：2026-12-01。

## 产品与技术
- 沿用柔和鼠尾草绿与奶白色系、克制布局与现有小羊素材。
- 两套形象（像素羊、敲键盘羊）必须保留，可在设置中切换；切换后共用同一份任务与记录。
- 技术栈：Tauri 2、React、TypeScript、Vite、SQLite；样式沿用原生 CSS，不引入重型 UI 框架。
- 当前先在 macOS 开发验收；跨平台可用性须在各自系统实测后报告。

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
| 外部任务提醒、路径探测与钩子接入 | src-tauri/src/integrations.rs |
| 专注时长、提醒时间、每日统计 | src-tauri/src/store.rs |
| 应用设置与形象偏好 | src-tauri/src/store.rs |
| 前端桌面数据调用 | src/lib/api.ts |
| 时间、日期的显示格式 | src/lib/format.ts |
| 小羊形象与状态素材 | src/components/Pet.tsx |
| 窗口内与跨应用敲击动画 | src/lib/useTypingReaction.ts |

## 验证与注释
- 新接口先写测试；日期、重复任务、持久化、暂停计时、提醒去重必须有测试。
- 中文代码注释标注日期。修改后运行类型检查、前端测试、构建、Rust 测试及桌面验证。
- 棘手 Bug 记录在 .knowledge/bug_index.md。
- 系统键盘联动仅传递敲击事件，不采集或存储输入内容；权限未开启时仍能使用全部待办功能。

## 2026-11-30 已确认的本轮升级
- 自定义日期时间控件、56px 等高任务行、固定计划与每日记录、英文词库和间隔复习合并实施。
- 继续现有原生 CSS，不引入新 UI 框架。AI 执行接入保留后续，当前不会触发 Codex/Gemini。
- 固定计划共享入口：src-tauri/src/routines.rs；词条归一化与复习共享入口：src-tauri/src/vocabulary.rs。
- 日期与时间控件共享入口：src/components/DatePicker.tsx、src/components/TimePicker.tsx。
- 词库和计划配置纳入版本化备份，兼容旧备份；数据库迁移前保存可恢复备份。
