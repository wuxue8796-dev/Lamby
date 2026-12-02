## 变更说明
<!-- 简要说明本次改动解决的问题或新增的能力 -->

## 验证清单
- [ ] `pnpm check` 通过
- [ ] `pnpm test` 通过
- [ ] `pnpm build` 通过
- [ ] `cargo test --manifest-path src-tauri/Cargo.toml --no-default-features` 通过
- [ ] 遵守单一取值入口约束（未绕过 `src/lib/api.ts`，不引入网络上报或按键字符采集）
