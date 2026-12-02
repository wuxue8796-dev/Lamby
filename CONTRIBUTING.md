# 参与贡献 / Contributing to Lamby

感谢你关注 **羊小隅 · Lamby**！本项目以个人自用与克制体验为第一原则，非常欢迎高质量的 Bug 反馈、跨平台适配与生态 Hook 贡献。

## 目录规范

```text
Lamby/
├── .github/                  # GitHub Issue / PR 模板与 CI 流水线
├── public/pets/              # 小羊形象素材（受 ART_LICENSE.md 保护）
├── scripts/                  # 本地签名与 macOS DMG 打包脚本
├── src/                      # React + TypeScript 前端界面
│   ├── components/           # 页面与独立交互组件（任务、专注条、固定计划、英文、设置、遮罩）
│   └── lib/                  # 唯一桌面调用入口（api.ts）、格式化（format.ts）、类型与 Hook
├── src-tauri/                # Tauri 2 + Rust 原生后端与 SQLite 持久化
│   ├── capabilities/         # Tauri 权限声明
│   ├── icons/                # 应用与托盘图标（受 ART_LICENSE.md 保护）
│   ├── migrations/           # SQLite Schema 迁移
│   ├── src/                  # 业务模块（store / routines / vocabulary / features / integrations / lunar / desktop / keyboard）
│   └── tests/                # Rust 集成测试
├── tests/                    # Vitest + Testing Library 前端与架构守卫测试
├── AGENTS.md                 # 模块单一取值入口清单与开发约束
├── ART_LICENSE.md            # 美术与品牌版权声明（All Rights Reserved）
├── LICENSE                   # 源代码开源协议（GNU GPL v3.0）
└── README.md                 # 项目说明与快速开始
```

## 开发约定

1. **单一取值入口**：新增或修改业务字段时，必须复用 [AGENTS.md](./AGENTS.md) 中列出的共享入口，禁止在前端直接拼业务口径或绕过 `src/lib/api.ts` 调用 Tauri `invoke`（仓库内置 `tests/architecture.test.ts` 守卫）。
2. **本地优先与隐私红线**：
   - 所有业务数据仅保存在本地 SQLite，不引入任何埋点、统计上报或云端强制登录。
   - 系统键盘监听（`src-tauri/src/keyboard.rs`）**只传递敲击脉冲信号**，严禁读取、记录或上传具体按键字符。
3. **测试驱动**：新增接口、提醒规则、跨天/农历日期计算或修复 Bug 时，请补充对应的 Vitest 或 `cargo test` 回归用例。
4. **保持克制**：Lamby 强调低打扰、轻密度桌面陪伴体验，提大功能 PR 前建议先开 Issue 对齐设计。

## 提交前验证

提交 Pull Request 前，请确保以下命令全部通过：

```bash
pnpm check
pnpm test
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml --no-default-features
```

## 开源协议说明

提交 PR 即表示你同意你的代码贡献在根目录 [LICENSE](./LICENSE)（GNU GPL v3.0）下发布。
