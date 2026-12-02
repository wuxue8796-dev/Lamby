// 2026-11-30：检查类型化前端与 Hooks，禁止隐藏真实错误。
import js from '@eslint/js';
import ts from 'typescript-eslint';
import globals from 'globals';
import hooks from 'eslint-plugin-react-hooks';
export default ts.config(js.configs.recommended, ...ts.configs.recommended, {
  files: ['**/*.{ts,tsx}'], languageOptions: { globals: { ...globals.browser, ...globals.node } },
  plugins: { 'react-hooks': hooks }, rules: { ...hooks.configs.recommended.rules },
});
