// 2026-12-03：首次启动 30 秒轻引导，支持顶栏一键切换中英文、自动探测本机 AI 工具、按需勾选扩展模块与开机自启。
import { useEffect, useState } from 'react';
import type { IntegrationStatus, IntegrationTool, Language, Send, Skin, Snapshot } from '../lib/types';
import { getAutostart, getIntegrations, setAutostart, setToolIntegration } from '../lib/api';
import { tr } from '../lib/i18n';
import { Pet } from './Pet';

export function OnboardingCard({ snapshot: s, send, onError }: {
  snapshot: Snapshot;
  send: Send;
  onError: (message: string) => void;
}) {
  const [lang, setLang] = useState<Language>(s.settings.language ?? 'zh');
  const [skin, setSkin] = useState<Skin>(s.settings.skin);
  const [showRoutines, setShowRoutines] = useState(s.settings.showRoutines);
  const [showVocabulary, setShowVocabulary] = useState(s.settings.showVocabulary);
  const [showAnniversaries, setShowAnniversaries] = useState(s.settings.showAnniversaries);
  const [autostart, setAutostartState] = useState(false);
  const [integration, setIntegration] = useState<IntegrationStatus | null>(null);
  const [working, setWorking] = useState(false);

  useEffect(() => {
    let disposed = false;
    void getIntegrations().then(st => { if (!disposed) setIntegration(st); }).catch(() => {});
    void getAutostart().then(enabled => { if (!disposed) setAutostartState(enabled); }).catch(() => {});
    return () => { disposed = true; };
  }, []);

  async function toggleTool(tool: IntegrationTool, connect: boolean) {
    setWorking(true);
    try {
      const st = await setToolIntegration(tool, connect);
      setIntegration(st);
    } catch (e) {
      onError(String(e));
    } finally {
      setWorking(false);
    }
  }

  async function finish(skip = false) {
    setWorking(true);
    try {
      if (!skip) {
        try {
          await setAutostart(autostart);
        } catch {
          // 浏览器预览或受限环境跳过自启错误，继续保存其余设置。
        }
      }
      await send({
        op: 'save_settings',
        settings: skip
          ? { ...s.settings, language: lang, onboardingDone: true }
          : { ...s.settings, language: lang, skin, showRoutines, showVocabulary, showAnniversaries, onboardingDone: true },
      });
    } catch (e) {
      onError(String(e));
    } finally {
      setWorking(false);
    }
  }

  const detectedTools: { key: IntegrationTool; name: string; connected: boolean; detected: boolean }[] = integration
    ? [
        { key: 'claude', name: 'Claude Code', connected: integration.claudeConnected, detected: integration.claudeDetected },
        { key: 'codex', name: 'Codex', connected: integration.codexConnected, detected: integration.codexDetected },
        { key: 'gemini', name: 'Gemini (Antigravity)', connected: integration.geminiConnected, detected: integration.geminiDetected },
      ]
    : [];
  const availableTools = detectedTools.filter(t => t.detected || t.connected);

  return (
    <section className="onboarding-card" aria-label={tr(lang, '欢迎使用羊小隅', 'Welcome to Lamby')}>
      <div className="onboarding-head">
        <div>
          <strong>{tr(lang, '欢迎来到羊小隅', 'Welcome to Lamby')}</strong>
          <p className="helper">{tr(lang, '30 秒选好你的小羊与提醒方式，随时可在设置修改。', 'Pick your sheep & alerts in 30s. Change anytime in Settings.')}</p>
        </div>
        <div className="onboarding-head-actions">
          <button type="button" className="text-button" onClick={() => setLang(l => (l === 'zh' ? 'en' : 'zh'))}>
            {lang === 'zh' ? 'EN' : '中文'}
          </button>
          <button type="button" className="text-button" disabled={working} onClick={() => void finish(true)}>{tr(lang, '跳过', 'Skip')}</button>
        </div>
      </div>

      <div className="onboarding-step">
        <span className="onboarding-step-label">{tr(lang, '1. 选一只陪伴小羊', '1. Choose your companion')}</span>
        <div className="skin-options compact">
          {(['bongo', 'pixel'] as const).map(item => (
            <button
              key={item}
              type="button"
              className={`skin-option ${skin === item ? 'selected' : ''}`}
              aria-pressed={skin === item}
              onClick={() => setSkin(item)}
            >
              <Pet skin={item} size={item === 'pixel' ? 40 : 48} />
              <span>{item === 'pixel' ? tr(lang, '像素羊宝宝', 'Pixel Sheep') : tr(lang, '敲键盘小羊', 'Typing Sheep')}</span>
            </button>
          ))}
        </div>
      </div>

      {availableTools.length > 0 && (
        <div className="onboarding-step">
          <span className="onboarding-step-label">{tr(lang, '2. 检测到以下 AI 工具，可一键接入完成冒泡', '2. Detected AI tools — enable bubbles in 1 click')}</span>
          <div className="onboarding-tools">
            {availableTools.map(tool => (
              <div className="onboarding-tool-row" key={tool.key}>
                <span>{tool.name}</span>
                <button
                  type="button"
                  className={tool.connected ? 'btn-ghost' : 'btn-sage'}
                  disabled={working}
                  onClick={() => void toggleTool(tool.key, !tool.connected)}
                >
                  {tool.connected ? tr(lang, '已接入', 'Connected') : tr(lang, '一键接入', 'Connect')}
                </button>
              </div>
            ))}
          </div>
        </div>
      )}

      <div className="onboarding-step">
        <span className="onboarding-step-label">
          {availableTools.length > 0 ? '3' : '2'}. {tr(lang, '按需开启轻量模块与自启', 'Optional modules & startup')}
        </span>
        <label className="check-label"><input type="checkbox" checked={showRoutines} onChange={e => setShowRoutines(e.target.checked)} />{tr(lang, '显示「固定计划」习惯打卡', 'Show Weekly Routines')}</label>
        <label className="check-label"><input type="checkbox" checked={showVocabulary} onChange={e => setShowVocabulary(e.target.checked)} />{tr(lang, '显示「英文」词库与间隔复习', 'Show English Vocabulary')}</label>
        <label className="check-label"><input type="checkbox" checked={showAnniversaries} onChange={e => setShowAnniversaries(e.target.checked)} />{tr(lang, '显示「节日与纪念」阴历/阳历提醒', 'Show Celebrations & Anniversaries')}</label>
        <label className="check-label"><input type="checkbox" checked={autostart} onChange={e => setAutostartState(e.target.checked)} />{tr(lang, '开机自动启动羊小隅', 'Launch Lamby at login')}</label>
      </div>

      <div className="onboarding-actions">
        <button type="button" className="btn-sage sp-submit-btn" disabled={working} onClick={() => void finish(false)}>
          {working ? tr(lang, '正在准备…', 'Starting…') : tr(lang, '开始陪伴', 'Get Started')}
        </button>
      </div>
    </section>
  );
}
