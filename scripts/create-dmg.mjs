// 2026-11-30：从已签名的应用建立拖放式安装映像，保留全部打包中间文件。
import './sign-macos.mjs';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

if (process.platform !== 'darwin') throw new Error('DMG 安装包需要在 macOS 上生成。');
const root = dirname(dirname(fileURLToPath(import.meta.url)));
const metadata = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
// 2026-12-02：支持通过 LAMBY_APP_PATH 指定多架构编译产出的 .app 路径，统一本机与 Release 工作流的 DMG 打包入口。
const app = process.env.LAMBY_APP_PATH
  ? resolve(process.env.LAMBY_APP_PATH)
  : join(root, 'src-tauri/target/release/bundle/macos/Lamby.app');
if (!existsSync(app)) throw new Error('请先运行 pnpm package 构建桌面应用。');
const stamp = new Date().toISOString().replace(/[^0-9]/g, '');
const output = process.argv[2] ? resolve(process.argv[2]) : join(root, 'outputs', `Lamby-${metadata.version}-${process.arch}-${stamp}.dmg`);
if (existsSync(output)) throw new Error(`输出文件已存在，请使用新的文件名：${output}`);
mkdirSync(dirname(output), { recursive: true });
mkdirSync(join(root, 'work'), { recursive: true });
const staging = mkdtempSync(join(root, 'work', 'dmg-stage-'));
execFileSync('/usr/bin/ditto', [app, join(staging, 'Lamby.app')], { stdio: 'inherit' });
symlinkSync('/Applications', join(staging, 'Applications'));
writeFileSync(join(staging, '安装说明.txt'), '羊小隅 · Lamby\n\n1. 将 Lamby.app 拖到 Applications 文件夹。\n2. 从“应用程序”打开 Lamby。\n3. 从待办面板进入固定计划和英文词库，设置中可以切换两套小羊。\n\n安装完成后可以推出此安装磁盘。\n');
execFileSync('/usr/bin/hdiutil', ['create', '-volname', 'Lamby 安装', '-srcfolder', staging, '-fs', 'HFS+', '-format', 'UDZO', output], { stdio: 'inherit' });
execFileSync('/usr/bin/hdiutil', ['verify', output], { stdio: 'inherit' });
console.log(`安装包已生成：${output}`);
