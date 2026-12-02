// 2026-11-30：固定本机开发地址，开发与桌面构建共享同一套 React 代码。
import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';
export default defineConfig({
  plugins: [react()], clearScreen: false,
  server: { port: 1420, strictPort: true, host: '127.0.0.1' },
  test: { environment: 'jsdom', include: ['tests/**/*.test.{ts,tsx}'], restoreMocks: true },
});
