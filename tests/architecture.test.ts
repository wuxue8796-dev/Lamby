// 2026-11-30：共享入口守卫，防止界面绕过后端另建数据源。
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join, relative } from 'node:path';
import { expect, it } from 'vitest';
function files(dir: string): string[] { return readdirSync(dir, { withFileTypes: true }).flatMap(entry => entry.isDirectory() ? files(join(dir, entry.name)) : /\.tsx?$/.test(entry.name) ? [join(dir, entry.name)] : []); }
it('界面不直接维护数据库或用浏览器存储替代本地后端', () => {
  for (const file of files(join(process.cwd(), 'src'))) {
    const source = readFileSync(file, 'utf8');
    expect(source, relative(process.cwd(), file)).not.toMatch(/\b(localStorage|sessionStorage|indexedDB)\b|SELECT\s+.+\s+FROM/i);
    if (!file.endsWith('/lib/api.ts')) expect(source, file).not.toMatch(/\binvoke\s*[<(]/);
  }
});
// 2026-12-03：原型同步守卫——本地存在 prototype.html 时确保每次 UI/UX 更新均同步记录可交互原型与演进时间轴（CI 仓库忽略原型草稿时不阻断）。
it('产品原型 HTML 记录最新 UI/UX 交互与演进时间轴', () => {
  const protoPath = join(process.cwd(), 'prototype.html');
  if (!existsSync(protoPath)) return;
  const proto = readFileSync(protoPath, 'utf8');
  expect(proto).toContain('id="v030-ux-hub"');
  expect(proto).toContain('2026-12-03');
  expect(proto).toContain('Claude Code');
  expect(proto).toContain('.v3-bubble.done');
  expect(proto).toContain('v3JumpToModules');
  expect(proto).toContain('v3-pet-mood-stage');
  // 2026-12-07：校验 v0.4.0 无感体验原型模块同步写入。
  expect(proto).toContain('id="v040-ambient-hub"');
  expect(proto).toContain('2026-12-07');
  expect(proto).toContain('v4SetAmbient');
  // 2026-12-14：校验 v0.4.1 性能与状态精度优化已同步记录原型。
  expect(proto).toContain('2026-12-14');
});
// 2026-12-14：守卫测试——App.tsx 不直接订阅 useTypingReaction，防止高频敲键触发整页重渲染。
it('打字联动下沉到局部小羊组件，App.tsx 不直接调用 useTypingReaction', () => {
  const appSource = readFileSync(join(process.cwd(), 'src/App.tsx'), 'utf8');
  expect(appSource).not.toContain('useTypingReaction');
});
