// 2026-12-03：设置页重构为 4 分组 Tab + 即时自动保存，新增 Claude Code 一键接入、开机自启、免打扰、提示音与模块显隐。
// 2026-12-01：设置页接入外部任务提醒（Herdr / Codex / Gemini / CLI）与跨电脑自适应路径配置。
// 2026-11-30：两套形象平等展示，可随时切换；系统权限仅在用户主动开启时请求。
import { useEffect, useState } from 'react';
import type { DndMode, IntegrationConfig, IntegrationStatus, IntegrationTool, Settings, Snapshot, Send } from '../lib/types';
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
import { playChime } from '../lib/sound';

export type SettingsTab = 'appearance' | 'focus' | 'ai' | 'modules';

const tabList: readonly [SettingsTab, string][] = [
  ['appearance', '外观'],
  ['focus', '专注与健康'],
  ['ai', 'AI 提醒'],
  ['modules', '模块与数据'],
];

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
  async function commitSettings(next: Settings, message = '已自动保存。') {
    setDraft(next);
    setWorking(true);
    setNotice('');
    try {
      if (next.notificationsEnabled && !s.settings.notificationsEnabled) {
        const { isPermissionGranted, requestPermission } = await import('@tauri-apps/plugin-notification');
        if (!(await isPermissionGranted()) && await requestPermission() !== 'granted') {
          throw new Error('系统通知未开启。小羊气泡仍可提醒；也可以到系统设置中允许通知。');
        }
      }
      if (await send({ op: 'save_settings', settings: next })) {
        setDirty(false);
        setNotice(message);
      }
    } catch (e) {
      onError(String(e));
    } finally {
      setWorking(false);
    }
  }

  function patchInstant(part: Partial<Settings>, message = '已自动保存。') {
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
      Number.isNaN(draft.hydrationIntervalMinutes)
    ) {
      return;
    }
    await commitSettings(draft, '设置已保存。');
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
      setNotice(`${labels[tool]} 已${connect ? '接入' : '断开'}。`);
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
      setNotice(actual ? '已开启开机自动启动。' : '已关闭开机自动启动。');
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
        setNotice(mode === 'off' ? '已关闭免打扰。' : mode === '1h' ? '已开启 1 小时会议免打扰。' : '已开启持续免打扰。');
      }
    } finally {
      setWorking(false);
    }
  }

  return (
    <div className="settings-body">
      <div className="settings-tabs" role="tablist" aria-label="设置分组">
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
        <div role="tabpanel" aria-label="外观设置">
          <div className="section-title">换个小羊陪你</div>
          <div className="skin-options">
            {(['pixel', 'bongo'] as const).map(skin => (
              <button
                key={skin}
                type="button"
                className={`skin-option ${s.settings.skin === skin ? 'selected' : ''}`}
                aria-pressed={s.settings.skin === skin}
                onClick={() => patchInstant({ skin }, '形象已切换。')}
              >
                <Pet skin={skin} size={skin === 'pixel' ? 50 : 58} />
                <span>{skin === 'pixel' ? '像素羊宝宝' : '敲键盘小羊'}</span>
              </button>
            ))}
          </div>

          <div className="settings-section">
            <div className="section-title">桌面形态与系统</div>
            <label>
              收起时显示
              <select
                value={draft.compactMode}
                onChange={e => patchInstant({ compactMode: e.target.value as Settings['compactMode'] })}
              >
                <option value="pet">独立小羊</option>
                <option value="capsule">待办胶囊</option>
              </select>
            </label>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.alwaysOnTop}
                onChange={e => patchInstant({ alwaysOnTop: e.target.checked })}
              />
              始终置顶
            </label>
            <label className="check-label">
              <input
                type="checkbox"
                checked={autostart}
                disabled={working}
                onChange={e => void toggleAutostart(e.target.checked)}
              />
              开机自动启动羊小隅
            </label>
          </div>

          <div className="settings-section">
            <div className="section-title">敲键盘互动</div>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.keyboardReaction}
                onChange={e => patchInstant({ keyboardReaction: e.target.checked })}
              />
              在其他应用打字时，小羊跟着敲键盘
            </label>
            {permission === false && (draft.keyboardReaction || s.settings.keyboardReaction) && (
              <p className="helper">
                跨应用打字尚未生效：更新安装包后，如系统设置中已勾选 Lamby，请先在「隐私与安全性 → 输入监控」选中 Lamby 点「-」移除再重新添加，并完全退出重开羊小隅。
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
                      setNotice(allowed ? '键盘联动权限已开启。' : '请在系统设置 → 隐私与安全性 → 输入监控中允许 Lamby；若之前已勾选，请点「-」移除后重新添加并重开应用，再点击检查权限。');
                    } catch (e) {
                      onError(String(e));
                    }
                  }}
                >
                  允许输入监控
                </button>
              )}
              <button
                className="text-button"
                type="button"
                onClick={async () => {
                  try {
                    const allowed = await keyboardPermission();
                    setPermission(allowed);
                    setNotice(allowed ? '权限已开启。' : '输入监控尚未生效。如系统设置中已勾选，请先在「隐私与安全性 → 输入监控」点「-」移除 Lamby 再重新添加，并完全退出重开羊小隅；其他功能仍可正常使用。');
                  } catch (e) {
                    onError(String(e));
                  }
                }}
              >
                检查权限
              </button>
            </div>
          </div>
        </div>
      )}

      {tab === 'focus' && (
        <form role="tabpanel" aria-label="专注与健康设置" onSubmit={e => { e.preventDefault(); void flushDraft(); }}>
          <div className="settings-section first">
            <div className="section-title">
              <span>会议 / 投屏免打扰</span>
              {s.dndActive && <span className="status-badge blocked">免打扰中</span>}
            </div>
            <div className="dnd-pills" role="group" aria-label="免打扰模式">
              {([['off', '关闭'], ['1h', '静音 1 小时'], ['indefinite', '直到手动关闭']] as const).map(([mode, label]) => (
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
            <p className="helper">
              {s.dndActive
                ? s.settings.dndMode === '1h' && s.settings.dndUntil
                  ? `免打扰生效至 ${clock(s.settings.dndUntil)}，期间暂停喝水弹窗、提示音与系统横幅。`
                  : '持续免打扰中，期间暂停喝水弹窗、提示音与系统横幅。'
                : '开会、录屏或演示时开启，一键静默非紧急提醒。'}
            </p>
          </div>

          <div className="settings-section">
            <div className="section-title">专注与休息保护</div>
            <label>
              专注时长（分钟）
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
              休息时长（分钟）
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
              专注结束时
              <select
                value={draft.focusEndAction}
                onChange={e => patchInstant({ focusEndAction: e.target.value as Settings['focusEndAction'] })}
              >
                <option value="none">仅提醒</option>
                <option value="overlay">全屏休息遮罩</option>
                <option value="lock_screen">强制系统锁屏</option>
              </select>
            </label>
            {draft.focusEndAction !== 'none' && (
              <p className="helper">
                {draft.focusEndAction === 'overlay'
                  ? '专注结束后将先倒数 10 秒（可延后 5 分钟），随后全屏柔光遮罩进入休息倒计时，紧急情况可长按 3 秒退出。'
                  : '专注结束后将先倒数 10 秒（可延后 5 分钟），随后自动锁定电脑屏幕，支持 macOS 与 Windows。'}
              </p>
            )}
            {draft.focusEndAction === 'overlay' && (
              <button
                type="button"
                className="btn-ghost"
                onClick={() => { setNotice(''); void previewBreakOverlay().catch(e => onError(String(e))); }}
              >
                预览遮罩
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
                    patchInstant({ soundEnabled: enabled }, enabled ? '已开启轻柔提示音。' : '已关闭提示音。');
                  }}
                />
                轻柔提示音（专注结束 / AI 冒泡）
              </label>
              <button type="button" className="text-button" onClick={() => playChime('done')}>试听</button>
            </div>
          </div>

          <div className="settings-section">
            <div className="section-title">喝口水，慢慢来</div>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.hydrationEnabled}
                onChange={e => patchInstant({ hydrationEnabled: e.target.checked })}
              />
              开启喝水提醒
            </label>
            <label>
              间隔（分钟）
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
            <TimePicker label="喝水开始" value={draft.hydrationStart} onChange={hydrationStart => patchInstant({ hydrationStart })} />
            <TimePicker label="喝水结束" value={draft.hydrationEnd} onChange={hydrationEnd => patchInstant({ hydrationEnd })} />
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.weekdaysOnly}
                onChange={e => patchInstant({ weekdaysOnly: e.target.checked })}
              />
              仅工作日提醒
            </label>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.deferDuringFocus}
                onChange={e => patchInstant({ deferDuringFocus: e.target.checked })}
              />
              专注结束后再提醒喝水
            </label>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.notificationsEnabled}
                onChange={e => patchInstant({ notificationsEnabled: e.target.checked })}
              />
              同时发送系统通知
            </label>
            <p className="helper">
              {s.hydration.paused ? '提醒已暂停。' : s.hydration.pending ? '等待喝水确认' : `下一次计划：${clock(s.hydration.nextAt)}`}
            </p>
            <button
              type="button"
              className="btn-ghost"
              onClick={() => void send({ op: 'pause_reminders', paused: !s.hydration.paused })}
            >
              {s.hydration.paused ? '恢复提醒' : '暂停提醒'}
            </button>
          </div>

          {dirty && (
            <div className="form-actions unsaved">
              <span className="helper">时长修改待确认</span>
              <button type="submit" className="btn-sage" disabled={working}>{working ? '正在保存…' : '保存设置'}</button>
            </div>
          )}
        </form>
      )}

      {tab === 'ai' && (
        <div role="tabpanel" aria-label="AI 提醒设置">
          {integration && customPaths ? (
            <div className="settings-section first">
              <div className="section-title">
                <span>AI Agent 任务冒泡</span>
                <button
                  type="button"
                  className="text-button"
                  disabled={working}
                  onClick={() => { setNotice(''); void sendTestExternalAlert().then(() => setNotice('已发送测试提醒。')).catch(e => onError(String(e))); }}
                >
                  发条测试提醒
                </button>
              </div>
              <label className="check-label">
                <input
                  type="checkbox"
                  checked={integration.config.enabled}
                  disabled={working}
                  onChange={e => void updateIntegration({ ...integration.config, enabled: e.target.checked }, '外部提醒总开关已更新。')}
                />
                接收 Claude / Codex / Gemini / Herdr 冒泡提醒
              </label>
              <label className="check-label">
                <input
                  type="checkbox"
                  checked={integration.config.herdrWatch}
                  disabled={working || !integration.config.enabled}
                  onChange={e => void updateIntegration({ ...integration.config, herdrWatch: e.target.checked }, 'Herdr 状态监听已更新。')}
                />
                自动监听 Herdr 任务（点气泡跳回分屏）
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
                    {integration.claudeConnected ? '断开' : '一键接入'}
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
                    {integration.codexConnected ? '断开' : '一键接入'}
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
                    {integration.geminiConnected ? '断开' : '一键接入'}
                  </button>
                </div>
                <div className="integration-row">
                  <div>
                    <strong>Herdr</strong>
                    <small>{integration.herdrBin ? (integration.herdrRunning ? '运行中 · 自动直连' : '已安装 · 启动后自动监听') : '未检测到 herdr-app'}</small>
                  </div>
                  <span className={`status-badge ${integration.herdrRunning ? 'completed' : ''}`}>
                    {integration.herdrRunning ? '运行中' : integration.herdrBin ? '已就绪' : '未安装'}
                  </span>
                </div>
              </div>
              <details className="integration-advanced">
                <summary>自定义路径覆盖与命令行接入</summary>
                <div className="integration-paths">
                  <label>Claude 设置<input placeholder="留空默认 ~/.claude/settings.json" value={customPaths.customClaudeSettings} onChange={e => setCustomPaths(p => p ? { ...p, customClaudeSettings: e.target.value } : p)} /></label>
                  <label>Codex 配置<input placeholder="留空默认 ~/.codex/config.toml" value={customPaths.customCodexConfig} onChange={e => setCustomPaths(p => p ? { ...p, customCodexConfig: e.target.value } : p)} /></label>
                  <label>Gemini 钩子<input placeholder="留空默认 ~/.gemini/config/hooks.json" value={customPaths.customGeminiHooks} onChange={e => setCustomPaths(p => p ? { ...p, customGeminiHooks: e.target.value } : p)} /></label>
                  <label>Herdr 命令<input placeholder="留空自动探测" value={customPaths.customHerdrBin} onChange={e => setCustomPaths(p => p ? { ...p, customHerdrBin: e.target.value } : p)} /></label>
                  <div className="sp-actions">
                    <button type="button" className="btn-ghost" disabled={working} onClick={() => void updateIntegration(customPaths, '自定义路径已保存。')}>保存路径</button>
                  </div>
                  <p className="helper">通用终端命令：<code>&quot;{integration.notifyScript}&quot; --source cli --title &quot;任务完成&quot;</code></p>
                </div>
              </details>
            </div>
          ) : (
            <p className="helper">正在检测本机 AI 工具配置…</p>
          )}
        </div>
      )}

      {tab === 'modules' && (
        <div role="tabpanel" aria-label="模块与数据设置">
          <div className="settings-section first">
            <div className="section-title">自用扩展模块 · 按需显隐</div>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.showRoutines}
                onChange={e => patchInstant({ showRoutines: e.target.checked }, '导航模块已更新。')}
              />
              显示「固定计划」习惯打卡
            </label>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.showVocabulary}
                onChange={e => patchInstant({ showVocabulary: e.target.checked }, '导航模块已更新。')}
              />
              显示「英文」词库与间隔复习
            </label>
            <label className="check-label">
              <input
                type="checkbox"
                checked={draft.showAnniversaries}
                onChange={e => patchInstant({ showAnniversaries: e.target.checked }, '导航模块已更新。')}
              />
              显示「节日与纪念」阴历/阳历提醒
            </label>
            <p className="helper">关闭仅隐藏入口保持首屏极简，已有计划、词条和纪念日数据会完整保留在本地 SQLite 中，随时可重新开启。</p>
          </div>

          <div className="settings-section">
            <div className="section-title">本地数据与引导</div>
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
                      setNotice(kind === 'export' ? '备份操作已结束。' : data ? '备份已合并。' : '已取消导入。');
                    } catch (e) {
                      onError(String(e));
                    } finally {
                      setWorking(false);
                    }
                  }}
                >
                  {kind === 'export' ? '导出备份' : '导入合并'}
                </button>
              ))}
              <button
                type="button"
                className="text-button"
                disabled={working}
                onClick={() => patchInstant({ onboardingDone: false }, '已重新开启欢迎引导。')}
              >
                重看引导
              </button>
            </div>
          </div>

          {s.archivedTasks.length > 0 && (
            <details className="settings-section">
              <summary>已归档任务（{s.archivedTasks.length}）</summary>
              <div className="archive-list">
                {s.archivedTasks.map(task => (
                  <div className="archive-item" key={task.id}>
                    <span>{task.title}</span>
                    <button type="button" className="btn-ghost" onClick={() => void send({ op: 'restore_task', id: task.id })}>恢复</button>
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
