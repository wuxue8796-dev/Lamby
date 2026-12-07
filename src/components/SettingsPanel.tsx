// 2026-12-03：设置页重构为 4 分组 Tab + 即时自动保存，新增中英文语言切换、Claude Code 接入、开机自启、免打扰、提示音与自用模块按需显隐。
// 2026-12-01：设置页接入外部任务提醒（Herdr / Codex / Gemini / CLI）与跨电脑自适应路径配置。
// 2026-11-30：两套形象平等展示，可随时切换；系统权限仅在用户主动开启时请求。
import { useEffect, useState } from 'react';
import type { AmbientSound, DndMode, IntegrationConfig, IntegrationStatus, IntegrationTool, Language, Settings, Snapshot, Send } from '../lib/types';
import { TimePicker } from './TimePicker';
import { Pet } from './Pet';
import {
  backup,
  getAutostart,
  getIntegrations,
  keyboardPermission,
  previewBreakOverlay,
  saveIntegrationConfig,
  sendTestExternalAlert,
  setAutostart,
  setToolIntegration,
} from '../lib/api';
import { clock } from '../lib/format';
import { tr } from '../lib/i18n';
import { playChime, previewAmbientSound } from '../lib/sound';

export type SettingsTab = 'appearance' | 'focus' | 'ai' | 'modules';

export function SettingsPanel({ snapshot: s, send, onSnapshot, onError, initialTab = 'appearance' }: {
  snapshot: Snapshot;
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

  useEffect(() => {
    setTab(initialTab);
  }, [initialTab]);

  useEffect(() => {
    if (!dirty) {
      setDraft(s.settings);
    }
  }, [s.settings, dirty]);

  useEffect(() => {
    let disposed = false;
    // 2026-11-30：从系统设置返回后重新检查，已授权时自动启动监听。
    const check = () => { void keyboardPermission().then(setPermission).catch(e => onError(String(e))); };
    check();
    window.addEventListener('focus', check);
    void getIntegrations().then(st => { if (!disposed) { setIntegration(st); setCustomPaths(st.config); } }).catch(() => {});
    void getAutostart().then(enabled => { if (!disposed) setAutostartState(enabled); }).catch(() => {});
    return () => { disposed = true; window.removeEventListener('focus', check); };
  }, [onError]);

  // 2026-12-03：所有离散开关与下拉统一即时落盘，彻底避免改完忘记点底部保存。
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
      Number.isNaN(draft.idleResetMinutes)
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
    const labels: Record<IntegrationTool, string> = {
      claude: 'Claude Code',
      codex: 'Codex',
      gemini: 'Gemini',
    };
    try {
      const st = await setToolIntegration(tool, connect);
      setIntegration(st);
      setCustomPaths(st.config);
      setNotice(
        lang === 'en'
          ? `${labels[tool]} ${connect ? 'connected' : 'disconnected'}.`
          : `${labels[tool]} 已${connect ? '接入' : '断开'}。`,
      );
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
        <div role="tabpanel" aria-label={tr(lang, '外观设置', 'Appearance settings')}>
          <div className="section-title">{tr(lang, '换个小羊陪你', 'Choose your sheep')}</div>
          <div className="skin-options">
            {(['pixel', 'bongo'] as const).map(skin => (
              <button
                key={skin}
                type="button"
                className={`skin-option ${s.settings.skin === skin ? 'selected' : ''}`}
                aria-pressed={s.settings.skin === skin}
                onClick={() => patchInstant({ skin }, tr(lang, '形象已切换。', 'Companion switched.'))}
              >
                <Pet skin={skin} size={skin === 'pixel' ? 50 : 58} />
                <span>{skin === 'pixel' ? tr(lang, '像素羊宝宝', 'Pixel Sheep') : tr(lang, '敲键盘小羊', 'Typing Sheep')}</span>
              </button>
            ))}
          </div>

          <div className="settings-section">
            <div className="section-title">{tr(lang, '语言与桌面形态', 'Language & Desktop')}</div>
            <div className="lang-row">
              <span>{tr(lang, '界面语言', 'Language')}</span>
              <div className="lang-switch" role="group" aria-label={tr(lang, '界面语言', 'Language')}>
                <button
                  type="button"
                  className={lang === 'zh' ? 'active' : ''}
                  aria-pressed={lang === 'zh'}
                  onClick={() => patchInstant({ language: 'zh' }, '已切换为简体中文。')}
                >
                  简体中文
                </button>
                <button
                  type="button"
                  className={lang === 'en' ? 'active' : ''}
                  aria-pressed={lang === 'en'}
                  onClick={() => patchInstant({ language: 'en' }, 'Switched to English.')}
                >
                  English
                </button>
              </div>
            </div>
            <label>
              {tr(lang, '收起时显示', 'Collapsed style')}
              <select
                value={draft.compactMode}
                onChange={e => patchInstant({ compactMode: e.target.value as Settings['compactMode'] })}
              >
                <option value="pet">{tr(lang, '独立小羊', 'Standalone Pet')}</option>
                <option value="capsule">{tr(lang, '待办胶囊', 'Compact Capsule')}</option>
              </select>
            </label>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.alwaysOnTop}
                onChange={e => patchInstant({ alwaysOnTop: e.target.checked })}
              />
              {tr(lang, '始终置顶', 'Always on top')}
            </label>
            <label className="check-label">
              <input
                type="checkbox"
                checked={autostart}
                disabled={working}
                onChange={e => void toggleAutostart(e.target.checked)}
              />
              {tr(lang, '开机自动启动羊小隅', 'Launch Lamby at login')}
            </label>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.edgePeek}
                onChange={e => patchInstant({ edgePeek: e.target.checked })}
              />
              {tr(lang, '靠屏边自动半隐（鼠标划过或有提醒时探出）', 'Auto-peek at screen edge (pops out on hover or alert)')}
            </label>
          </div>

          <div className="settings-section">
            <div className="section-title">{tr(lang, '全局快捷键（零权限）', 'Global Shortcuts')}</div>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.globalShortcuts}
                onChange={e => patchInstant({ globalShortcuts: e.target.checked })}
              />
              {tr(lang, '启用全局快捷键', 'Enable global shortcuts')}
            </label>
            <div className="shortcut-grid" aria-label={tr(lang, '快捷键列表', 'Shortcut list')}>
              {(() => {
                const isMac = typeof navigator === 'undefined' || /Mac/i.test(navigator.platform || navigator.userAgent || 'Mac');
                const mod = isMac ? '⌥⇧' : 'Alt+Shift+';
                return (
                  <>
                    <div className="shortcut-item"><span>{tr(lang, '展开 / 收起面板', 'Toggle panel')}</span><kbd>{mod}L</kbd></div>
                    <div className="shortcut-item"><span>{tr(lang, '快速专注 / 暂停', 'Quick focus / pause')}</span><kbd>{mod}F</kbd></div>
                    <div className="shortcut-item"><span>{tr(lang, '切换会议免打扰', 'Toggle meeting DND')}</span><kbd>{mod}D</kbd></div>
                  </>
                );
              })()}
            </div>
          </div>

          <div className="settings-section">
            <div className="section-title">{tr(lang, '敲键盘互动', 'Typing Reaction')}</div>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.keyboardReaction}
                onChange={e => patchInstant({ keyboardReaction: e.target.checked })}
              />
              {tr(lang, '在其他应用打字时，小羊跟着敲键盘', 'React to typing across all apps')}
            </label>
            {permission === false && (draft.keyboardReaction || s.settings.keyboardReaction) && (
              <p className="helper">
                {tr(
                  lang,
                  '跨应用打字尚未生效：更新安装包后，如系统设置中已勾选 Lamby，请先在「隐私与安全性 → 输入监控」选中 Lamby 点「-」移除再重新添加，并完全退出重开羊小隅。',
                  'Global typing inactive: after reinstalling an ad-hoc build, remove and re-add Lamby under System Settings → Privacy & Security → Input Monitoring, then restart Lamby.',
                )}
              </p>
            )}
            <div className="inline-actions">
              {permission === false && (
                <button
                  className="btn-ghost"
                  type="button"
                  onClick={async () => {
                    try {
                      const allowed = await keyboardPermission(true);
                      setPermission(allowed);
                      setNotice(
                        allowed
                          ? tr(lang, '键盘联动权限已开启。', 'Input Monitoring granted.')
                          : tr(lang, '请在系统设置 → 隐私与安全性 → 输入监控中允许 Lamby；若之前已勾选，请点「-」移除后重新添加并重开应用，再点击检查权限。', 'Allow Lamby in System Settings → Privacy & Security → Input Monitoring, then restart and re-check.'),
                      );
                    } catch (e) {
                      onError(String(e));
                    }
                  }}
                >
                  {tr(lang, '允许输入监控', 'Grant Input Monitoring')}
                </button>
              )}
              <button
                className="text-button"
                type="button"
                onClick={async () => {
                  try {
                    const allowed = await keyboardPermission();
                    setPermission(allowed);
                    setNotice(
                      allowed
                        ? tr(lang, '权限已开启。', 'Permission active.')
                        : tr(lang, '输入监控尚未生效。如系统设置中已勾选，请先在「隐私与安全性 → 输入监控」点「-」移除 Lamby 再重新添加，并完全退出重开羊小隅；其他功能仍可正常使用。', 'Input Monitoring is not active yet. All other features work normally.'),
                    );
                  } catch (e) {
                    onError(String(e));
                  }
                }}
              >
                {tr(lang, '检查权限', 'Check permission')}
              </button>
            </div>
          </div>
        </div>
      )}

      {tab === 'focus' && (
        <form role="tabpanel" aria-label={tr(lang, '专注与健康设置', 'Focus & Health settings')} onSubmit={e => { e.preventDefault(); void flushDraft(); }}>
          <div className="settings-section first">
            <div className="section-title">
              <span>{tr(lang, '会议 / 投屏免打扰', 'Meeting / Screen-Share DND')}</span>
              {s.dndActive && (
                <span className="status-badge blocked">
                  {s.autoDndActive && s.settings.dndMode === 'off'
                    ? (s.autoDndReason === 'mic'
                      ? tr(lang, '自动免打扰 · 会议中', 'Auto-DND · Mic')
                      : tr(lang, '自动免打扰 · 演示中', 'Auto-DND · Presenting'))
                    : tr(lang, '免打扰中', 'Muted')}
                </span>
              )}
            </div>
            <div className="dnd-pills" role="group" aria-label={tr(lang, '免打扰模式', 'DND mode')}>
              {([
                ['off', tr(lang, '关闭', 'Off')],
                ['1h', tr(lang, '静音 1 小时', 'Mute 1h')],
                ['indefinite', tr(lang, '直到手动关闭', 'Until off')],
              ] as const).map(([mode, label]) => (
                <button
                  key={mode}
                  type="button"
                  className={s.settings.dndMode === mode ? 'active' : ''}
                  aria-pressed={s.settings.dndMode === mode}
                  disabled={working}
                  onClick={() => void selectDnd(mode)}
                >
                  {label}
                </button>
              ))}
            </div>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.autoMeetingDnd}
                onChange={e => patchInstant({ autoMeetingDnd: e.target.checked })}
              />
              {tr(lang, '开会 / 投屏自动免打扰（零录音权限）', 'Auto-mute during meetings & presentations (no mic permission)')}
            </label>
            <p className="helper">
              {s.autoDndActive && s.settings.dndMode === 'off'
                ? (s.autoDndReason === 'mic'
                  ? tr(lang, '已检测到麦克风正在通话或开会，自动暂缓喝水弹窗、提示音与强制遮罩，结束后自动恢复。', 'Microphone activity detected — reminders, chimes, and break overlays are paused automatically.')
                  : tr(lang, '已检测到全屏演示或投屏状态，自动暂缓提醒与强制遮罩，结束后自动恢复。', 'Presentation mode detected — reminders and break overlays are paused automatically.'))
                : s.dndActive
                  ? s.settings.dndMode === '1h' && s.settings.dndUntil
                    ? tr(lang, `免打扰生效至 ${clock(s.settings.dndUntil)}，期间暂停喝水弹窗、提示音与系统横幅。`, `Muted until ${clock(s.settings.dndUntil)} — hydration popups, chimes, and OS banners are paused.`)
                    : tr(lang, '持续免打扰中，期间暂停喝水弹窗、提示音与系统横幅。', 'Muted indefinitely — hydration popups, chimes, and OS banners are paused.')
                  : tr(lang, '开会、录屏或演示时自动静默非紧急提醒，也可随时手动开启 1 小时静音。', 'Automatically mutes reminders during meetings or presentations, or mute manually anytime.')}
            </p>
          </div>

          <div className="settings-section">
            <div className="section-title">{tr(lang, '专注与休息保护', 'Focus & Break Protection')}</div>
            <label>
              {tr(lang, '专注时长（分钟）', 'Focus length (min)')}
              <input
                required
                type="number"
                min={1}
                max={240}
                value={draft.focusMinutes}
                onChange={e => patchDraft({ focusMinutes: e.target.valueAsNumber })}
                onBlur={() => void flushDraft()}
              />
            </label>
            <label>
              {tr(lang, '休息时长（分钟）', 'Break length (min)')}
              <input
                required
                type="number"
                min={1}
                max={120}
                value={draft.breakMinutes}
                onChange={e => patchDraft({ breakMinutes: e.target.valueAsNumber })}
                onBlur={() => void flushDraft()}
              />
            </label>
            <label>
              {tr(lang, '专注结束时', 'When focus ends')}
              <select
                value={draft.focusEndAction}
                onChange={e => patchInstant({ focusEndAction: e.target.value as Settings['focusEndAction'] })}
              >
                <option value="none">{tr(lang, '仅提醒', 'Reminder only')}</option>
                <option value="overlay">{tr(lang, '全屏休息遮罩', 'Full-screen break overlay')}</option>
                <option value="lock_screen">{tr(lang, '强制系统锁屏', 'Lock system screen')}</option>
              </select>
            </label>
            {draft.focusEndAction !== 'none' && (
              <p className="helper">
                {draft.focusEndAction === 'overlay'
                  ? tr(lang, '专注结束后将先倒数 10 秒（可延后 5 分钟），随后全屏柔光遮罩进入休息倒计时，紧急情况可长按 3 秒退出。', 'Starts a 10s countdown (snooze 5m), then opens a full-screen soft break overlay (hold 3s to exit early).')
                  : tr(lang, '专注结束后将先倒数 10 秒（可延后 5 分钟），随后自动锁定电脑屏幕，支持 macOS 与 Windows。', 'Starts a 10s countdown (snooze 5m), then locks your screen on macOS or Windows.')}
              </p>
            )}
            {draft.focusEndAction === 'overlay' && (
              <button
                type="button"
                className="btn-ghost"
                onClick={() => { setNotice(''); void previewBreakOverlay().catch(e => onError(String(e))); }}
              >
                {tr(lang, '预览遮罩', 'Preview overlay')}
              </button>
            )}
            <div className="sound-row">
              <label className="check-label">
                <input
                  type="checkbox"
                  checked={draft.soundEnabled}
                  onChange={e => {
                    const enabled = e.target.checked;
                    if (enabled) playChime('done');
                    patchInstant({ soundEnabled: enabled }, enabled ? tr(lang, '已开启轻柔提示音。', 'Gentle chimes enabled.') : tr(lang, '已关闭提示音。', 'Chimes muted.'));
                  }}
                />
                {tr(lang, '轻柔提示音（专注结束 / AI 冒泡）', 'Gentle chimes (focus / AI alerts)')}
              </label>
              <button type="button" className="text-button" onClick={() => playChime('done')}>{tr(lang, '试听', 'Test')}</button>
            </div>

            <div className="ambient-block">
              <div className="ambient-head">
                <span>{tr(lang, '专注白噪音（零体积离线合成）', 'Focus Ambient Sound (Offline)')}</span>
                {draft.ambientSound !== 'off' && (
                  <button
                    type="button"
                    className="text-button"
                    onClick={() => previewAmbientSound(draft.ambientSound, draft.ambientVolume)}
                  >
                    {tr(lang, '试听', 'Preview')}
                  </button>
                )}
              </div>
              <div className="ambient-pills" role="group" aria-label={tr(lang, '专注白噪音类型', 'Ambient sound type')}>
                {([
                  ['off', tr(lang, '关闭', 'Off')],
                  ['rain', tr(lang, '细雨', 'Rain')],
                  ['brown', tr(lang, '暖棕噪', 'Brown')],
                  ['fireplace', tr(lang, '暖炉', 'Hearth')],
                ] as readonly [AmbientSound, string][]).map(([kind, label]) => (
                  <button
                    key={kind}
                    type="button"
                    className={draft.ambientSound === kind ? 'active' : ''}
                    aria-pressed={draft.ambientSound === kind}
                    onClick={() => {
                      if (kind !== 'off') previewAmbientSound(kind, draft.ambientVolume);
                      patchInstant({ ambientSound: kind });
                    }}
                  >
                    {label}
                  </button>
                ))}
              </div>
              {draft.ambientSound !== 'off' && (
                <>
                  <label className="volume-row">
                    <span>{tr(lang, `音量（${draft.ambientVolume}%）`, `Volume (${draft.ambientVolume}%)`)}</span>
                    <input
                      type="range"
                      aria-label={tr(lang, '白噪音音量', 'Ambient volume')}
                      min={5}
                      max={100}
                      step={5}
                      value={draft.ambientVolume}
                      onChange={e => patchDraft({ ambientVolume: Number(e.target.value) })}
                      onMouseUp={() => void flushDraft()}
                      onKeyUp={() => void flushDraft()}
                      onBlur={() => void flushDraft()}
                    />
                  </label>
                  <label className="check-label">
                    <input
                      type="checkbox"
                      checked={draft.ambientOnlyDuringFocus}
                      onChange={e => patchInstant({ ambientOnlyDuringFocus: e.target.checked })}
                    />
                    {tr(lang, '仅在专注进行时播放（免打扰自动静音）', 'Play only while focusing (auto-mutes in DND)')}
                  </label>
                </>
              )}
            </div>
          </div>

          <div className="settings-section">
            <div className="section-title">{tr(lang, '离开工位无感检测', 'Away Detection')}</div>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.idleResetEnabled}
                onChange={e => patchInstant({ idleResetEnabled: e.target.checked })}
              />
              {tr(lang, '离开电脑归来后自动顺延喝水提醒', 'Auto-defer hydration after stepping away')}
            </label>
            <label>
              {tr(lang, '离开判定（分钟）', 'Away threshold (min)')}
              <input
                required
                type="number"
                min={1}
                max={60}
                value={draft.idleResetMinutes}
                onChange={e => patchDraft({ idleResetMinutes: e.target.valueAsNumber })}
                onBlur={() => void flushDraft()}
              />
            </label>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.pauseFocusOnAway}
                onChange={e => patchInstant({ pauseFocusOnAway: e.target.checked })}
              />
              {tr(lang, '离开工位时自动暂停专注计时', 'Auto-pause focus timer when away')}
            </label>
            <p className="helper">
              {tr(
                lang,
                '仅读取系统空闲秒数与锁屏态（无需输入监控或摄像头权限），看视频或演示时不会误判为离开。',
                'Uses OS idle time & lock state only (no camera or input monitoring permission); skips detection during videos or presentations.',
              )}
            </p>
          </div>

          <div className="settings-section">
            <div className="section-title">{tr(lang, '喝口水，慢慢来', 'Hydration Reminders')}</div>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.hydrationEnabled}
                onChange={e => patchInstant({ hydrationEnabled: e.target.checked })}
              />
              {tr(lang, '开启喝水提醒', 'Enable hydration reminders')}
            </label>
            <label>
              {tr(lang, '间隔（分钟）', 'Interval (min)')}
              <input
                required
                type="number"
                min={1}
                max={1440}
                value={draft.hydrationIntervalMinutes}
                onChange={e => patchDraft({ hydrationIntervalMinutes: e.target.valueAsNumber })}
                onBlur={() => void flushDraft()}
              />
            </label>
            <TimePicker label={tr(lang, '喝水开始', 'Start time')} value={draft.hydrationStart} onChange={hydrationStart => patchInstant({ hydrationStart })} />
            <TimePicker label={tr(lang, '喝水结束', 'End time')} value={draft.hydrationEnd} onChange={hydrationEnd => patchInstant({ hydrationEnd })} />
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.weekdaysOnly}
                onChange={e => patchInstant({ weekdaysOnly: e.target.checked })}
              />
              {tr(lang, '仅工作日提醒', 'Weekdays only')}
            </label>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.deferDuringFocus}
                onChange={e => patchInstant({ deferDuringFocus: e.target.checked })}
              />
              {tr(lang, '专注结束后再提醒喝水', 'Defer during focus')}
            </label>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.notificationsEnabled}
                onChange={e => patchInstant({ notificationsEnabled: e.target.checked })}
              />
              {tr(lang, '同时发送系统通知', 'Also send OS notifications')}
            </label>
            <p className="helper">
              {s.hydration.paused
                ? tr(lang, '提醒已暂停。', 'Hydration reminders paused.')
                : s.hydration.pending
                  ? tr(lang, '等待喝水确认', 'Waiting for water check-in')
                  : tr(lang, `下一次计划：${clock(s.hydration.nextAt)}`, `Next reminder: ${clock(s.hydration.nextAt)}`)}
            </p>
            <button
              type="button"
              className="btn-ghost"
              onClick={() => void send({ op: 'pause_reminders', paused: !s.hydration.paused })}
            >
              {s.hydration.paused ? tr(lang, '恢复提醒', 'Resume') : tr(lang, '暂停提醒', 'Pause')}
            </button>
          </div>

          {dirty && (
            <div className="form-actions unsaved">
              <span className="helper">{tr(lang, '时长修改待确认', 'Unsaved duration changes')}</span>
              <button type="submit" className="btn-sage" disabled={working}>{working ? tr(lang, '正在保存…', 'Saving…') : tr(lang, '保存设置', 'Save')}</button>
            </div>
          )}
        </form>
      )}

      {tab === 'ai' && (
        <div role="tabpanel" aria-label={tr(lang, 'AI 提醒设置', 'AI Alert settings')}>
          {integration && customPaths ? (
            <div className="settings-section first">
              <div className="section-title">
                <span>{tr(lang, 'AI Agent 任务冒泡', 'AI Agent Bubbles')}</span>
                <button
                  type="button"
                  className="text-button"
                  disabled={working}
                  onClick={() => { setNotice(''); void sendTestExternalAlert().then(() => setNotice(tr(lang, '已发送测试提醒。', 'Test alert sent.'))).catch(e => onError(String(e))); }}
                >
                  {tr(lang, '发条测试提醒', 'Send test')}
                </button>
              </div>
              <label className="check-label">
                <input
                  type="checkbox"
                  checked={integration.config.enabled}
                  disabled={working}
                  onChange={e => void updateIntegration({ ...integration.config, enabled: e.target.checked }, tr(lang, '外部提醒总开关已更新。', 'External alerts updated.'))}
                />
                {tr(lang, '接收 Claude / Codex / Gemini / Herdr 冒泡提醒', 'Receive Claude / Codex / Gemini / Herdr alerts')}
              </label>
              <label className="check-label">
                <input
                  type="checkbox"
                  checked={integration.config.herdrWatch}
                  disabled={working || !integration.config.enabled}
                  onChange={e => void updateIntegration({ ...integration.config, herdrWatch: e.target.checked }, tr(lang, 'Herdr 状态监听已更新。', 'Herdr watch updated.'))}
                />
                {tr(lang, '自动监听 Herdr 任务（点气泡跳回分屏）', 'Watch Herdr terminals (click to jump back)')}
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
                    onClick={() => void toggleTool('claude', !integration.claudeConnected)}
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
                    onClick={() => void toggleTool('codex', !integration.codexConnected)}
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
                    onClick={() => void toggleTool('gemini', !integration.geminiConnected)}
                  >
                    {integration.geminiConnected ? tr(lang, '断开', 'Disconnect') : tr(lang, '一键接入', 'Connect')}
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
              <details className="integration-advanced">
                <summary>{tr(lang, '自定义路径覆盖与命令行接入', 'Custom paths & CLI notifier')}</summary>
                <div className="integration-paths">
                  <label>Claude<input placeholder="~/.claude/settings.json" value={customPaths.customClaudeSettings} onChange={e => setCustomPaths(p => p ? { ...p, customClaudeSettings: e.target.value } : p)} /></label>
                  <label>Codex<input placeholder="~/.codex/config.toml" value={customPaths.customCodexConfig} onChange={e => setCustomPaths(p => p ? { ...p, customCodexConfig: e.target.value } : p)} /></label>
                  <label>Gemini<input placeholder="~/.gemini/config/hooks.json" value={customPaths.customGeminiHooks} onChange={e => setCustomPaths(p => p ? { ...p, customGeminiHooks: e.target.value } : p)} /></label>
                  <label>Herdr<input placeholder={tr(lang, '留空自动探测', 'Auto-detect')} value={customPaths.customHerdrBin} onChange={e => setCustomPaths(p => p ? { ...p, customHerdrBin: e.target.value } : p)} /></label>
                  <div className="sp-actions">
                    <button type="button" className="btn-ghost" disabled={working} onClick={() => void updateIntegration(customPaths, tr(lang, '自定义路径已保存。', 'Custom paths saved.'))}>{tr(lang, '保存路径', 'Save paths')}</button>
                  </div>
                  <p className="helper">{tr(lang, '通用终端命令：', 'CLI command: ')}<code>&quot;{integration.notifyScript}&quot; --source cli --title &quot;Done&quot;</code></p>
                </div>
              </details>
            </div>
          ) : (
            <p className="helper">{tr(lang, '正在检测本机 AI 工具配置…', 'Detecting local AI tools…')}</p>
          )}
        </div>
      )}

      {tab === 'modules' && (
        <div role="tabpanel" aria-label={tr(lang, '模块与数据设置', 'Modules & Data settings')}>
          <div className="settings-section first">
            <div className="section-title">{tr(lang, '自用扩展模块 · 按需显隐', 'Optional Modules')}</div>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.showRoutines}
                onChange={e => patchInstant({ showRoutines: e.target.checked }, tr(lang, '导航模块已更新。', 'Modules updated.'))}
              />
              {tr(lang, '显示「固定计划」习惯打卡', 'Show Weekly Routines')}
            </label>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.showVocabulary}
                onChange={e => patchInstant({ showVocabulary: e.target.checked }, tr(lang, '导航模块已更新。', 'Modules updated.'))}
              />
              {tr(lang, '显示「英文」词库与间隔复习', 'Show English Vocabulary')}
            </label>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.showAnniversaries}
                onChange={e => patchInstant({ showAnniversaries: e.target.checked }, tr(lang, '导航模块已更新。', 'Modules updated.'))}
              />
              {tr(lang, '显示「节日与纪念」阴历/阳历提醒', 'Show Celebrations & Anniversaries')}
            </label>
            <p className="helper">{tr(lang, '关闭仅隐藏入口保持首屏极简，已有计划、词条和纪念日数据会完整保留在本地 SQLite 中，随时可重新开启。', 'Hiding only removes navigation tabs for a cleaner view. All local SQLite records remain safely stored.')}</p>
          </div>

          <div className="settings-section">
            <div className="section-title">{tr(lang, '本地数据与引导', 'Local Backup & Onboarding')}</div>
            <div className="backup-actions">
              {(['export', 'import'] as const).map(kind => (
                <button
                  className="btn-ghost"
                  key={kind}
                  disabled={working}
                  onClick={async () => {
                    setWorking(true);
                    setNotice('');
                    try {
                      const data = await backup(kind);
                      if (data) onSnapshot(data);
                      setNotice(
                        kind === 'export'
                          ? tr(lang, '备份操作已结束。', 'Backup export finished.')
                          : data
                            ? tr(lang, '备份已合并。', 'Backup merged.')
                            : tr(lang, '已取消导入。', 'Import cancelled.'),
                      );
                    } catch (e) {
                      onError(String(e));
                    } finally {
                      setWorking(false);
                    }
                  }}
                >
                  {kind === 'export' ? tr(lang, '导出备份', 'Export JSON') : tr(lang, '导入合并', 'Import & Merge')}
                </button>
              ))}
              <button
                type="button"
                className="text-button"
                disabled={working}
                onClick={() => patchInstant({ onboardingDone: false }, tr(lang, '已重新开启欢迎引导。', 'Welcome guide re-enabled.'))}
              >
                {tr(lang, '重看引导', 'Replay guide')}
              </button>
            </div>
          </div>

          {s.archivedTasks.length > 0 && (
            <details className="settings-section">
              <summary>{tr(lang, `已归档任务（${s.archivedTasks.length}）`, `Archived tasks (${s.archivedTasks.length})`)}</summary>
              <div className="archive-list">
                {s.archivedTasks.map(task => (
                  <div className="archive-item" key={task.id}>
                    <span>{task.title}</span>
                    <button type="button" className="btn-ghost" onClick={() => void send({ op: 'restore_task', id: task.id })}>{tr(lang, '恢复', 'Restore')}</button>
                  </div>
                ))}
              </div>
            </details>
          )}
        </div>
      )}

      {notice && <p className="settings-notice" role="status">{notice}</p>}
    </div>
  );
}
