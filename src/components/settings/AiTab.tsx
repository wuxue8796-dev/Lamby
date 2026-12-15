// 2026-12-14：从 SettingsPanel 拆出「AI 提醒」分组 Tab，注明 Claude Code 完整三态（working/blocked/done）与非 Herdr 窗口唤起。
import type { IntegrationConfig, IntegrationStatus, IntegrationTool, Language } from '../../lib/types';
import { sendTestExternalAlert } from '../../lib/api';
import { tr } from '../../lib/i18n';

export function AiTab({
  lang,
  working,
  integration,
  customPaths,
  setCustomPaths,
  onUpdateIntegration,
  onToggleTool,
  onNotice,
  onError,
}: {
  lang: Language;
  working: boolean;
  integration: IntegrationStatus | null;
  customPaths: IntegrationConfig | null;
  setCustomPaths: React.Dispatch<React.SetStateAction<IntegrationConfig | null>>;
  onUpdateIntegration: (cfg: IntegrationConfig, msg: string) => Promise<void>;
  onToggleTool: (tool: IntegrationTool, connect: boolean) => Promise<void>;
  onNotice: (msg: string) => void;
  onError: (msg: string) => void;
}) {
  return (
    <div role="tabpanel" aria-label={tr(lang, 'AI 提醒设置', 'AI Alert settings')}>
      {integration && customPaths ? (
        <div className="settings-section first">
          <div className="section-title">
            <span>{tr(lang, 'AI Agent 任务冒泡', 'AI Agent Bubbles')}</span>
            <button
              type="button"
              className="text-button"
              disabled={working}
              onClick={() => {
                onNotice('');
                void sendTestExternalAlert()
                  .then(() => onNotice(tr(lang, '已发送测试提醒。', 'Test alert sent.')))
                  .catch(e => onError(String(e)));
              }}
            >
              {tr(lang, '发条测试提醒', 'Send test')}
            </button>
          </div>
          <label className="check-label">
            <input
              type="checkbox"
              checked={integration.config.enabled}
              disabled={working}
              onChange={e => void onUpdateIntegration({ ...integration.config, enabled: e.target.checked }, tr(lang, '外部提醒总开关已更新。', 'External alerts updated.'))}
            />
            {tr(lang, '接收 Claude / Cursor / Codex / OpenCode / Gemini / Herdr 提醒', 'Receive Claude / Cursor / Codex / OpenCode / Gemini / Herdr alerts')}
          </label>
          <label className="check-label">
            <input
              type="checkbox"
              checked={integration.config.herdrWatch}
              disabled={working || !integration.config.enabled}
              onChange={e => void onUpdateIntegration({ ...integration.config, herdrWatch: e.target.checked }, tr(lang, 'Herdr 状态监听已更新。', 'Herdr watch updated.'))}
            />
            {tr(lang, '自动监听 Herdr 任务（点气泡跳回分屏）', 'Watch Herdr terminals (click to jump back)')}
          </label>
          <label className="check-label">
            <input
              type="checkbox"
              checked={Boolean(integration.config.passiveSessionWatch)}
              disabled={working || !integration.config.enabled}
              onChange={e => void onUpdateIntegration({ ...integration.config, passiveSessionWatch: e.target.checked }, tr(lang, '只读会话探测已更新。', 'Read-only session watch updated.'))}
            />
            {tr(lang, '零配置只读会话兜底（仅检测文件更新时间，不读正文）', 'Zero-config read-only session fallback (mtime only, never reads content)')}
          </label>
          <div className="integration-card">
            <div className="integration-row">
              <div>
                <strong>Claude Code</strong>
                <small>{integration.claudeSettingsPath}</small>
              </div>
              <button
                type="button"
                className={integration.claudeConnected ? 'btn-ghost' : 'btn-sage'}
                disabled={working}
                onClick={() => void onToggleTool('claude', !integration.claudeConnected)}
              >
                {integration.claudeConnected ? tr(lang, '断开', 'Disconnect') : tr(lang, '一键接入', 'Connect')}
              </button>
            </div>
            <div className="integration-row">
              <div>
                <strong>Codex</strong>
                <small>{integration.codexConfigPath}</small>
              </div>
              <button
                type="button"
                className={integration.codexConnected ? 'btn-ghost' : 'btn-sage'}
                disabled={working}
                onClick={() => void onToggleTool('codex', !integration.codexConnected)}
              >
                {integration.codexConnected ? tr(lang, '断开', 'Disconnect') : tr(lang, '一键接入', 'Connect')}
              </button>
            </div>
            <div className="integration-row">
              <div>
                <strong>Gemini (Antigravity)</strong>
                <small>{integration.geminiHooksPath}</small>
              </div>
              <button
                type="button"
                className={integration.geminiConnected ? 'btn-ghost' : 'btn-sage'}
                disabled={working}
                onClick={() => void onToggleTool('gemini', !integration.geminiConnected)}
              >
                {integration.geminiConnected ? tr(lang, '断开', 'Disconnect') : tr(lang, '一键接入', 'Connect')}
              </button>
            </div>
            <div className="integration-row">
              <div>
                <strong>Cursor</strong>
                <small>{integration.cursorHooksPath ?? '~/.cursor/hooks.json'}</small>
              </div>
              <button
                type="button"
                className={integration.cursorConnected ? 'btn-ghost' : 'btn-sage'}
                disabled={working}
                onClick={() => void onToggleTool('cursor', !integration.cursorConnected)}
              >
                {integration.cursorConnected ? tr(lang, '断开', 'Disconnect') : tr(lang, '一键接入', 'Connect')}
              </button>
            </div>
            <div className="integration-row">
              <div>
                <strong>OpenCode</strong>
                <small>{integration.opencodePluginPath ?? '~/.config/opencode/plugins/lamby-notify.js'}</small>
              </div>
              <button
                type="button"
                className={integration.opencodeConnected ? 'btn-ghost' : 'btn-sage'}
                disabled={working}
                onClick={() => void onToggleTool('opencode', !integration.opencodeConnected)}
              >
                {integration.opencodeConnected ? tr(lang, '断开', 'Disconnect') : tr(lang, '一键接入', 'Connect')}
              </button>
            </div>
            <div className="integration-row">
              <div>
                <strong>Herdr</strong>
                <small>
                  {integration.herdrBin
                    ? (integration.herdrRunning ? tr(lang, '运行中 · 自动直连', 'Running · Live watch') : tr(lang, '已安装 · 启动后自动监听', 'Installed · Auto-watches when launched'))
                    : tr(lang, '未检测到 herdr-app', 'herdr-app not detected')}
                </small>
              </div>
              <span className={`status-badge ${integration.herdrRunning ? 'completed' : ''}`}>
                {integration.herdrRunning ? tr(lang, '运行中', 'Running') : integration.herdrBin ? tr(lang, '已就绪', 'Ready') : tr(lang, '未安装', 'Not found')}
              </span>
            </div>
          </div>
          <p className="helper">
            {tr(
              lang,
              'Claude Code 已支持工作中 / 待审批 / 已完成完整三态并记录耗时；非 Herdr 终端气泡点击「去看看」将自动唤起对应终端或 IDE。',
              'Claude Code supports full Working / Blocked / Done states with duration tracking; clicking "Open" brings the source terminal or IDE to front.',
            )}
          </p>
          <details className="integration-advanced">
            <summary>{tr(lang, '自定义路径覆盖与命令行接入', 'Custom paths & CLI notifier')}</summary>
            <div className="integration-paths">
              <label>Claude<input placeholder="~/.claude/settings.json" value={customPaths.customClaudeSettings} onChange={e => setCustomPaths(p => p ? { ...p, customClaudeSettings: e.target.value } : p)} /></label>
              <label>Cursor<input placeholder="~/.cursor/hooks.json" value={customPaths.customCursorHooks ?? ''} onChange={e => setCustomPaths(p => p ? { ...p, customCursorHooks: e.target.value } : p)} /></label>
              <label>OpenCode<input placeholder="~/.config/opencode/plugins/lamby-notify.js" value={customPaths.customOpencodePlugin ?? ''} onChange={e => setCustomPaths(p => p ? { ...p, customOpencodePlugin: e.target.value } : p)} /></label>
              <label>Codex<input placeholder="~/.codex/config.toml" value={customPaths.customCodexConfig} onChange={e => setCustomPaths(p => p ? { ...p, customCodexConfig: e.target.value } : p)} /></label>
              <label>Gemini<input placeholder="~/.gemini/config/hooks.json" value={customPaths.customGeminiHooks} onChange={e => setCustomPaths(p => p ? { ...p, customGeminiHooks: e.target.value } : p)} /></label>
              <label>Herdr<input placeholder={tr(lang, '留空自动探测', 'Auto-detect')} value={customPaths.customHerdrBin} onChange={e => setCustomPaths(p => p ? { ...p, customHerdrBin: e.target.value } : p)} /></label>
              <div className="sp-actions">
                <button type="button" className="btn-ghost" disabled={working} onClick={() => void onUpdateIntegration(customPaths, tr(lang, '自定义路径已保存。', 'Custom paths saved.'))}>{tr(lang, '保存路径', 'Save paths')}</button>
              </div>
              <p className="helper">{tr(lang, '通用通知命令：', 'Notify CLI: ')}<code>&quot;{integration.notifyScript}&quot; --source cli --title &quot;Done&quot;</code></p>
              <p className="helper">{tr(lang, 'Raycast / 快捷键控制：', 'Raycast / CLI control: ')}<code>&quot;{integration.notifyScript}&quot; --cmd focus-start</code> / <code>dnd-1h</code> / <code>toggle</code></p>
            </div>
          </details>
        </div>
      ) : (
        <p className="helper">{tr(lang, '正在检测本机 AI 工具配置…', 'Detecting local AI tools…')}</p>
      )}
    </div>
  );
}
