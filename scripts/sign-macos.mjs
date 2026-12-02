// 2026-11-30：补齐本机应用包的临时签名与资源封印，不替代开发者签名和公证。
// 2026-12-02：支持通过 LAMBY_APP_PATH 指定交叉编译目标 .app 路径，复用同一签名入口供 CI Release 调用。
import { execFileSync } from 'node:child_process';
import { resolve } from 'node:path';
if (process.platform === 'darwin') {
  const app = resolve(process.env.LAMBY_APP_PATH || 'src-tauri/target/release/bundle/macos/Lamby.app');
  if (!process.env.APPLE_SIGNING_IDENTITY) {
    execFileSync('/usr/bin/codesign', ['--force', '--deep', '--sign', '-', '--timestamp=none', app], { stdio: 'inherit' });
  }
  execFileSync('/usr/bin/codesign', ['--verify', '--deep', '--strict', app], { stdio: 'inherit' });
  console.log('macOS 应用签名结构校验通过。');
}
