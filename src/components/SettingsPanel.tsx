// 2026-12-01：设置页接入外部任务提醒（Herdr / Codex / Gemini / CLI）与跨电脑自适应路径配置。
// 2026-12-01：当跨应用打字已开启但输入监控未生效时，给出移除旧授权并重加的引导。
// 2026-11-30：按用户要求精简常驻说明小字，保留业务内容与操作反馈。
// 2026-11-30：两套形象平等展示，可随时切换；系统权限仅在用户主动开启时请求。
import { useEffect, useState } from 'react';
import type { IntegrationConfig, IntegrationStatus, Settings, Snapshot, Send } from '../lib/types';
import {TimePicker} from './TimePicker';
import { Pet } from './Pet';
import { backup, getIntegrations, keyboardPermission, previewBreakOverlay, saveIntegrationConfig, sendTestExternalAlert, setToolIntegration } from '../lib/api';
import { clock } from '../lib/format';
export function SettingsPanel({ snapshot: s, send, onSnapshot, onError }: { snapshot: Snapshot; send: Send; onSnapshot: (s: Snapshot) => void; onError: (e: string) => void }) {
  const [draft, setDraft] = useState(s.settings);
  const [dirty, setDirty] = useState(false);
  const [permission, setPermission] = useState<boolean | null>(null);
  const [working, setWorking] = useState(false);
  const [notice, setNotice] = useState('');
  const [integration, setIntegration] = useState<IntegrationStatus | null>(null);
  const [customPaths, setCustomPaths] = useState<IntegrationConfig | null>(null);
  useEffect(() => {
    let disposed = false;
    // 2026-11-30：从系统设置返回后重新检查，已授权时自动启动监听。
    const check = () => { void keyboardPermission().then(setPermission).catch(e => onError(String(e))); };
    check(); window.addEventListener('focus', check);
    void getIntegrations().then(st => { if (!disposed) { setIntegration(st); setCustomPaths(st.config); } }).catch(() => {});
    return () => { disposed = true; window.removeEventListener('focus', check); };
  }, [onError]);
  async function updateIntegration(nextCfg: IntegrationConfig, message: string) {
    setWorking(true); setNotice('');
    try {
      const st = await saveIntegrationConfig(nextCfg);
      setIntegration(st); setCustomPaths(st.config); setNotice(message);
    } catch (e) { onError(String(e)); } finally { setWorking(false); }
  }
  async function toggleTool(tool: 'codex' | 'gemini', connect: boolean) {
    setWorking(true); setNotice('');
    try {
      const st = await setToolIntegration(tool, connect);
      setIntegration(st); setCustomPaths(st.config);
      setNotice(`${tool === 'codex' ? 'Codex' : 'Gemini'} 已${connect ? '接入' : '断开'}。`);
    } catch (e) { onError(String(e)); } finally { setWorking(false); }
  }
  function patch(part: Partial<Settings>) { setDraft(d => ({ ...d, ...part })); setDirty(true); setNotice(''); }
  const saved = !dirty;
  async function changeSkin(skin: Settings['skin']) {
    const settings = { ...s.settings, skin };
    if (await send({ op: 'save_settings', settings })) { setDraft(d => ({ ...d, skin })); setNotice('形象已切换。'); }
  }
  async function save() {
    setWorking(true);setNotice('');
    try {
      if (draft.notificationsEnabled && !s.settings.notificationsEnabled) {
        const { isPermissionGranted, requestPermission } = await import('@tauri-apps/plugin-notification');
        if (!(await isPermissionGranted()) && await requestPermission() !== 'granted') throw new Error('系统通知未开启。小羊气泡仍可提醒；也可以到系统设置中允许通知。');
      }
      if (await send({ op: 'save_settings', settings: draft })) { setDirty(false); setNotice('设置已保存。'); }
    } catch (e) { onError(String(e)); } finally { setWorking(false); }
  }
  return <div className="settings-body">
    <div className="section-title">换个小羊陪你</div><div className="skin-options">{(['pixel', 'bongo'] as const).map(skin => <button key={skin} className={`skin-option ${s.settings.skin === skin ? 'selected' : ''}`} aria-pressed={s.settings.skin === skin} onClick={() => void changeSkin(skin)}><Pet skin={skin} size={skin === 'pixel' ? 50 : 58} /><span>{skin === 'pixel' ? '像素羊宝宝' : '敲键盘小羊'}</span></button>)}</div>
    <form onSubmit={e => { e.preventDefault(); void save(); }}>
      <div className="settings-section"><div className="section-title">桌面与专注</div><label>收起时显示<select value={draft.compactMode} onChange={e => patch({ compactMode: e.target.value as Settings['compactMode'] })}><option value="pet">独立小羊</option><option value="capsule">待办胶囊</option></select></label><label className="check-label"><input type="checkbox" checked={draft.alwaysOnTop} onChange={e => patch({ alwaysOnTop: e.target.checked })} />始终置顶</label><label>专注时长（分钟）<input required type="number" min={1} max={240} value={draft.focusMinutes} onChange={e => patch({ focusMinutes: e.target.valueAsNumber })} /></label><label>休息时长（分钟）<input required type="number" min={1} max={120} value={draft.breakMinutes} onChange={e => patch({ breakMinutes: e.target.valueAsNumber })} /></label><label>专注结束时<select value={draft.focusEndAction} onChange={e => patch({ focusEndAction: e.target.value as Settings['focusEndAction'] })}><option value="none">仅提醒</option><option value="overlay">全屏休息遮罩</option><option value="lock_screen">强制系统锁屏</option></select></label>{draft.focusEndAction !== 'none' && <p className="helper">{draft.focusEndAction === 'overlay' ? '专注结束后将先倒数 10 秒（可延后 5 分钟），随后全屏柔光遮罩进入休息倒计时，紧急情况可长按 3 秒退出。' : '专注结束后将先倒数 10 秒（可延后 5 分钟），随后自动锁定电脑屏幕，支持 macOS 与 Windows。'}</p>}{draft.focusEndAction === 'overlay' && <button type="button" className="btn-ghost" onClick={() => { setNotice(''); void previewBreakOverlay().catch(e => onError(String(e))); }}>预览遮罩</button>}</div>
      <div className="settings-section"><div className="section-title">喝口水，慢慢来</div><label className="check-label"><input type="checkbox" checked={draft.hydrationEnabled} onChange={e => patch({ hydrationEnabled: e.target.checked })} />开启喝水提醒</label><label>间隔（分钟）<input required type="number" min={1} max={1440} value={draft.hydrationIntervalMinutes} onChange={e => patch({ hydrationIntervalMinutes: e.target.valueAsNumber })} /></label><TimePicker label="喝水开始" value={draft.hydrationStart} onChange={hydrationStart=>patch({hydrationStart})}/><TimePicker label="喝水结束" value={draft.hydrationEnd} onChange={hydrationEnd=>patch({hydrationEnd})}/><label className="check-label"><input type="checkbox" checked={draft.weekdaysOnly} onChange={e => patch({ weekdaysOnly: e.target.checked })} />仅工作日提醒</label><label className="check-label"><input type="checkbox" checked={draft.deferDuringFocus} onChange={e => patch({ deferDuringFocus: e.target.checked })} />专注结束后再提醒喝水</label><label className="check-label"><input type="checkbox" checked={draft.notificationsEnabled} onChange={e => patch({ notificationsEnabled: e.target.checked })} />同时发送系统通知</label><p className="helper">{s.hydration.paused ? '提醒已暂停。' : s.hydration.pending ? '等待喝水确认' : `下一次计划：${clock(s.hydration.nextAt)}`}</p><button type="button" className="btn-ghost" onClick={() => void send({ op: 'pause_reminders', paused: !s.hydration.paused })}>{s.hydration.paused ? '恢复提醒' : '暂停提醒'}</button></div>
      <div className="settings-section"><div className="section-title">敲键盘互动</div><label className="check-label"><input type="checkbox" checked={draft.keyboardReaction} onChange={e => patch({ keyboardReaction: e.target.checked })} />在其他应用打字时，小羊跟着敲键盘</label>{permission === false && (draft.keyboardReaction || s.settings.keyboardReaction) && <p className="helper">跨应用打字尚未生效：更新安装包后，如系统设置中已勾选 Lamby，请先在「隐私与安全性 → 输入监控」选中 Lamby 点「-」移除再重新添加，并完全退出重开羊小隅。</p>}{permission === false && <button className="btn-ghost" type="button" onClick={async () => { try { const allowed = await keyboardPermission(true); setPermission(allowed); setNotice(allowed ? '键盘联动权限已开启，保存设置即可。' : '请在系统设置 → 隐私与安全性 → 输入监控中允许 Lamby；若之前已勾选，请点「-」移除后重新添加并重开应用，再点击检查权限。'); } catch (e) { onError(String(e)); } }}>允许输入监控</button>}<button className="text-button" type="button" onClick={async () => { try { const allowed = await keyboardPermission(); setPermission(allowed); setNotice(allowed ? '权限已开启。' : '输入监控尚未生效。如系统设置中已勾选，请先在「隐私与安全性 → 输入监控」点「-」移除 Lamby 再重新添加，并完全退出重开羊小隅；其他功能仍可正常使用。'); } catch (e) { onError(String(e)); } }}>检查权限</button></div>
      <div className={`form-actions ${!saved ? 'unsaved' : ''}`}>{!saved && <span className="helper">有尚未保存的设置</span>}<button type="submit" className="btn-sage" disabled={working || saved}>{working ? '正在保存…' : '保存设置'}</button></div>
    </form>
    {integration && customPaths && <div className="settings-section">
      <div className="section-title">外部任务提醒<button type="button" className="text-button" disabled={working} onClick={() => { setNotice(''); void sendTestExternalAlert().then(() => setNotice('已发送测试提醒。')).catch(e => onError(String(e))); }}>发条测试提醒</button></div>
      <label className="check-label"><input type="checkbox" checked={integration.config.enabled} disabled={working} onChange={e => void updateIntegration({ ...integration.config, enabled: e.target.checked }, '外部提醒总开关已更新。')} />接收 Herdr / Codex / Gemini 完成提醒</label>
      <label className="check-label"><input type="checkbox" checked={integration.config.herdrWatch} disabled={working || !integration.config.enabled} onChange={e => void updateIntegration({ ...integration.config, herdrWatch: e.target.checked }, 'Herdr 状态监听已更新。')} />自动监听 Herdr 任务（点气泡跳回分屏）</label>
      <div className="integration-card">
        <div className="integration-row">
          <div><strong>Herdr</strong><small>{integration.herdrBin ? (integration.herdrRunning ? '运行中 · 自动直连' : '已安装 · 启动后自动监听') : '未检测到 herdr-app'}</small></div>
          <span className={`status-badge ${integration.herdrRunning ? 'completed' : ''}`}>{integration.herdrRunning ? '运行中' : integration.herdrBin ? '已就绪' : '未安装'}</span>
        </div>
        <div className="integration-row">
          <div><strong>Codex</strong><small>{integration.codexConfigPath}</small></div>
          <button type="button" className={integration.codexConnected ? 'btn-ghost' : 'btn-sage'} disabled={working} onClick={() => void toggleTool('codex', !integration.codexConnected)}>{integration.codexConnected ? '断开' : '一键接入'}</button>
        </div>
        <div className="integration-row">
          <div><strong>Gemini (Antigravity)</strong><small>{integration.geminiHooksPath}</small></div>
          <button type="button" className={integration.geminiConnected ? 'btn-ghost' : 'btn-sage'} disabled={working} onClick={() => void toggleTool('gemini', !integration.geminiConnected)}>{integration.geminiConnected ? '断开' : '一键接入'}</button>
        </div>
      </div>
      <details className="integration-advanced">
        <summary>不同电脑路径覆盖与命令行接入</summary>
        <div className="integration-paths">
          <label>Herdr 命令<input placeholder="留空自动探测" value={customPaths.customHerdrBin} onChange={e => setCustomPaths(p => p ? { ...p, customHerdrBin: e.target.value } : p)} /></label>
          <label>Codex 配置<input placeholder="留空默认 ~/.codex/config.toml" value={customPaths.customCodexConfig} onChange={e => setCustomPaths(p => p ? { ...p, customCodexConfig: e.target.value } : p)} /></label>
          <label>Gemini 钩子<input placeholder="留空默认 ~/.gemini/config/hooks.json" value={customPaths.customGeminiHooks} onChange={e => setCustomPaths(p => p ? { ...p, customGeminiHooks: e.target.value } : p)} /></label>
          <div className="sp-actions"><button type="button" className="btn-ghost" disabled={working} onClick={() => void updateIntegration(customPaths, '自定义路径已保存。')}>保存路径</button></div>
          <p className="helper">通用终端命令：<code>&quot;{integration.notifyScript}&quot; --source cli --title &quot;任务完成&quot;</code></p>
        </div>
      </details>
    </div>}
    <div className="settings-section"><div className="section-title">本地数据</div><div className="backup-actions">{(['export', 'import'] as const).map(kind => <button className="btn-ghost" key={kind} disabled={working} onClick={async () => { setWorking(true); setNotice(''); try { const data = await backup(kind); if (data) onSnapshot(data); setNotice(kind === 'export' ? '备份操作已结束。' : data ? '备份已合并。' : '已取消导入。'); } catch (e) { onError(String(e)); } finally { setWorking(false); } }}>{kind === 'export' ? '导出备份' : '导入合并'}</button>)}</div></div>
    {s.archivedTasks.length > 0 && <details className="settings-section"><summary>已归档任务（{s.archivedTasks.length}）</summary><div className="archive-list">{s.archivedTasks.map(task => <div className="archive-item" key={task.id}><span>{task.title}</span><button className="btn-ghost" onClick={() => void send({ op: 'restore_task', id: task.id })}>恢复</button></div>)}</div></details>}
    {notice && <p className="settings-notice" role="status">{notice}</p>}
  </div>;
}
