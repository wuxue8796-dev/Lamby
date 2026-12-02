// 2026-11-30：共享入口守卫，防止界面绕过后端另建数据源。
import { readFileSync, readdirSync } from 'node:fs';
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
