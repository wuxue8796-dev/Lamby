// 2026-11-30：补齐本机应用包的临时签名与资源封印，不替代开发者签名和公证。
import { execFileSync } from 'node:child_process';
import { resolve } from 'node:path';
if (process.platform === 'darwin') {
  const app = resolve('src-tauri/target/release/bundle/macos/Lamby.app');
  if (!process.env.APPLE_SIGNING_IDENTITY) {
    execFileSync('/usr/bin/codesign', ['--force', '--deep', '--sign', '-', '--timestamp=none', app], { stdio: 'inherit' });
  }
  execFileSync('/usr/bin/codesign', ['--verify', '--deep', '--strict', app], { stdio: 'inherit' });
  console.log('macOS 应用签名结构校验通过。');
}
