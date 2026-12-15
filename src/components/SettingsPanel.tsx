// 2026-12-14：按 4 个独立 Tab 组件拆分 SettingsPanel，降低单文件体积与重渲染范围，同时接入自定义皮肤包与本机状态诊断。
// 2026-12-03：设置页重构为 4 分组 Tab + 即时自动保存，新增中英文语言切换、Claude Code 接入、开机自启、免打扰、提示音与自用模块按需显隐。
// 2026-11-30：两套形象平等展示，可随时切换；系统权限仅在用户主动开启时请求。
import { useEffect, useState } from 'react';
import type { CustomSkin, DndMode, IntegrationConfig, IntegrationStatus, IntegrationTool, Language, Send, Settings, Snapshot } from '../lib/types';
import {
  getAutostart,
  getIntegrations,
  keyboardPermission,
  saveIntegrationConfig,
  setAutostart,
  setToolIntegration,
} from '../lib/api';
import { tr } from '../lib/i18n';
import { AppearanceTab } from './settings/AppearanceTab';
import { FocusTab } from './settings/FocusTab';
import { AiTab } from './settings/AiTab';
import { ModulesTab } from './settings/ModulesTab';

export type SettingsTab = 'appearance' | 'focus' | 'ai' | 'modules';

export function SettingsPanel({ snapshot: s, customSkins = [], onRefreshSkins, send, onSnapshot, onError, initialTab = 'appearance' }: {
  snapshot: Snapshot;
  customSkins?: CustomSkin[];
  onRefreshSkins?: () => void;
  send: Send;
  onSnapshot: (s: Snapshot) => void;
  onError: (e: string) => void;
  initialTab?: SettingsTab;
}) {
  const [tab, setTab] = useState<SettingsTab>(initialTab);
  const [draft, setDraft] = useState<Settings>(s.settings);
  const [dirty, setDirty] = useState(false);
  const [permission, setPermission] = useState<boolean | null>(null);
  const [autostart, setAutostartState] = useState<boolean>(false);
  const [working, setWorking] = useState(false);
  const [notice, setNotice] = useState('');
  const [integration, setIntegration] = useState<IntegrationStatus | null>(null);
  const [customPaths, setCustomPaths] = useState<IntegrationConfig | null>(null);

  const lang: Language = draft.language ?? s.settings.language ?? 'zh';
  const tabList: readonly [SettingsTab, string][] = [
    ['appearance', tr(lang, '外观', 'Look')],
    ['focus', tr(lang, '专注与健康', 'Focus')],
    ['ai', tr(lang, 'AI 提醒', 'AI Alerts')],
    ['modules', tr(lang, '模块与数据', 'Modules')],
  ];

  useEffect(() => { setTab(initialTab); }, [initialTab]);
  useEffect(() => { if (!dirty) setDraft(s.settings); }, [s.settings, dirty]);

  useEffect(() => {
    let disposed = false;
    const check = () => { void keyboardPermission().then(setPermission).catch(e => onError(String(e))); };
    check();
    window.addEventListener('focus', check);
    void getIntegrations().then(st => { if (!disposed) { setIntegration(st); setCustomPaths(st.config); } }).catch(() => {});
    void getAutostart().then(enabled => { if (!disposed) setAutostartState(enabled); }).catch(() => {});
    return () => { disposed = true; window.removeEventListener('focus', check); };
  }, [onError]);

  async function commitSettings(next: Settings, message?: string) {
    const nextLang: Language = next.language ?? lang;
    setDraft(next);
    setWorking(true);
    setNotice('');
    try {
      if (next.notificationsEnabled && !s.settings.notificationsEnabled) {
        const { isPermissionGranted, requestPermission } = await import('@tauri-apps/plugin-notification');
        if (!(await isPermissionGranted()) && await requestPermission() !== 'granted') {
          throw new Error(tr(nextLang, '系统通知未开启。小羊气泡仍可提醒；也可以到系统设置中允许通知。', 'System notifications are off. Lamby bubbles still work, or enable notifications in System Settings.'));
        }
      }
      if (await send({ op: 'save_settings', settings: next })) {
        setDirty(false);
        setNotice(message ?? tr(nextLang, '已自动保存。', 'Saved automatically.'));
      }
    } catch (e) {
      onError(String(e));
    } finally {
      setWorking(false);
    }
  }

  function patchInstant(part: Partial<Settings>, message?: string) {
    void commitSettings({ ...draft, ...part }, message);
  }

  function patchDraft(part: Partial<Settings>) {
    setDraft(d => ({ ...d, ...part }));
    setDirty(true);
    setNotice('');
  }

  async function flushDraft() {
    if (!dirty || working) return;
    if (
      Number.isNaN(draft.focusMinutes) ||
      Number.isNaN(draft.breakMinutes) ||
      Number.isNaN(draft.hydrationIntervalMinutes) ||
      Number.isNaN(draft.idleResetMinutes) ||
      Number.isNaN(draft.eyeCareIntervalMinutes)
    ) {
      return;
    }
    await commitSettings(draft, tr(lang, '设置已保存。', 'Settings saved.'));
  }

  async function updateIntegration(nextCfg: IntegrationConfig, message: string) {
    setWorking(true);
    setNotice('');
    try {
      const st = await saveIntegrationConfig(nextCfg);
      setIntegration(st);
      setCustomPaths(st.config);
      setNotice(message);
    } catch (e) {
      onError(String(e));
    } finally {
      setWorking(false);
    }
  }

  async function toggleTool(tool: IntegrationTool, connect: boolean) {
    setWorking(true);
    setNotice('');
    const labels: Record<IntegrationTool, string> = { claude: 'Claude Code', codex: 'Codex', gemini: 'Gemini', cursor: 'Cursor', opencode: 'OpenCode' };
    try {
      const st = await setToolIntegration(tool, connect);
      setIntegration(st);
      setCustomPaths(st.config);
      setNotice(lang === 'en' ? `${labels[tool]} ${connect ? 'connected' : 'disconnected'}.` : `${labels[tool]} 已${connect ? '接入' : '断开'}。`);
    } catch (e) {
      onError(String(e));
    } finally {
      setWorking(false);
    }
  }

  async function toggleAutostart(enabled: boolean) {
    setWorking(true);
    setNotice('');
    try {
      const actual = await setAutostart(enabled);
      setAutostartState(actual);
      setNotice(actual ? tr(lang, '已开启开机自动启动。', 'Launch at login enabled.') : tr(lang, '已关闭开机自动启动。', 'Launch at login disabled.'));
    } catch (e) {
      onError(String(e));
    } finally {
      setWorking(false);
    }
  }

  async function selectDnd(mode: DndMode) {
    setWorking(true);
    setNotice('');
    try {
      if (await send({ op: 'set_dnd', mode })) {
        setNotice(
          mode === 'off'
            ? tr(lang, '已关闭免打扰。', 'Do Not Disturb turned off.')
            : mode === '1h'
              ? tr(lang, '已开启 1 小时会议免打扰。', 'Muted for 1 hour.')
              : tr(lang, '已开启持续免打扰。', 'Muted until turned off.'),
        );
      }
    } finally {
      setWorking(false);
    }
  }

  return (
    <div className="settings-body">
      <div className="settings-tabs" role="tablist" aria-label={tr(lang, '设置分组', 'Settings sections')}>
        {tabList.map(([key, label]) => (
          <button
            key={key}
            type="button"
            role="tab"
            aria-selected={tab === key}
            className={tab === key ? 'active' : ''}
            onClick={() => { void flushDraft(); setTab(key); setNotice(''); }}
          >
            {label}
          </button>
        ))}
      </div>

      {tab === 'appearance' && (
        <AppearanceTab
          snapshot={s}
          draft={draft}
          lang={lang}
          autostart={autostart}
          permission={permission}
          working={working}
          customSkins={customSkins}
          onRefreshSkins={onRefreshSkins}
          onToggleAutostart={toggleAutostart}
          onPermissionChange={setPermission}
          onNotice={setNotice}
          onError={onError}
          patchInstant={patchInstant}
        />
      )}

      {tab === 'focus' && (
        <FocusTab
          snapshot={s}
          draft={draft}
          lang={lang}
          dirty={dirty}
          working={working}
          send={send}
          onSelectDnd={selectDnd}
          onNotice={setNotice}
          onError={onError}
          patchInstant={patchInstant}
          patchDraft={patchDraft}
          flushDraft={flushDraft}
        />
      )}

      {tab === 'ai' && (
        <AiTab
          lang={lang}
          working={working}
          integration={integration}
          customPaths={customPaths}
          setCustomPaths={setCustomPaths}
          onUpdateIntegration={updateIntegration}
          onToggleTool={toggleTool}
          onNotice={setNotice}
          onError={onError}
        />
      )}

      {tab === 'modules' && (
        <ModulesTab
          snapshot={s}
          draft={draft}
          lang={lang}
          working={working}
          setWorking={setWorking}
          send={send}
          onSnapshot={onSnapshot}
          onNotice={setNotice}
          onError={onError}
          patchInstant={patchInstant}
        />
      )}

      {notice && <p className="settings-notice" role="status">{notice}</p>}
    </div>
  );
}
