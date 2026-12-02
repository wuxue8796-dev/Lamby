// 2026-11-30：原型视觉迁移；面板状态与业务计时分离，两种形象共享后端。
import { useCallback, useEffect, useRef, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import * as api from './lib/api';
import type { Action, ExternalAlert, Snapshot, View } from './lib/types';
import { Pet, type PetState } from './components/Pet';
import {RoutinePanel} from './components/RoutinePanel';
import {VocabularyPanel} from './components/VocabularyPanel';
import { TaskPanel } from './components/TaskPanel';
import { FocusBar } from './components/FocusBar';
import { SettingsPanel } from './components/SettingsPanel';
import { useTypingReaction } from './lib/useTypingReaction';
import { clock } from './lib/format';
// 2026-12-01：接入外部任务提醒气泡、小泡泡连线与来源上下文展示，不影响喝水确认与打字敲击动画。
const sourceLabels: Record<string, string> = { herdr: 'Herdr', codex: 'Codex', gemini: 'Gemini', claude: 'Claude', cli: '任务' };
function alertHeading(alert: ExternalAlert): string {
  const label = sourceLabels[alert.source] ?? alert.source;
  const prefix = `${label} `;
  if (alert.title.startsWith(prefix)) {
    const rest = alert.title.slice(prefix.length).trim();
    if (rest) return rest;
  }
  return alert.title;
}
function BubbleTrail({ status }: { status?: string }) {
  return (
    <span className={`bubble-trail ${status === 'blocked' ? 'blocked' : ''}`} aria-hidden="true">
      <i />
      <i />
      <i />
    </span>
  );
}
// 2026-12-01：主导航合并待办筛选，upcoming 专用于展示「节日与纪念」，普通远期任务统一归入待安排。
const taskViews = [['today', '今天'], ['week', '本周'], ['upcoming', '节日与纪念'], ['inbox', '待安排'], ['done', '已完成']] as const;
type Section = 'tasks' | 'routines' | 'words';
export function TaskNavigation({ section, view, onSectionChange, onViewChange }: {
  section: Section; view: View; onSectionChange: (section: Section) => void; onViewChange: (view: View) => void;
}) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const outside = (event: PointerEvent) => { if (!root.current?.contains(event.target as Node)) setOpen(false); };
    document.addEventListener('pointerdown', outside);
    const frame = requestAnimationFrame(() => menu.current?.querySelector<HTMLButtonElement>('[aria-checked="true"]')?.focus());
    return () => { document.removeEventListener('pointerdown', outside); cancelAnimationFrame(frame); };
  }, [open]);
  function close() { setOpen(false); trigger.current?.focus(); }
  return <nav ref={root} className="module-tabs" aria-label="功能导航" onKeyDown={event => {
    if (event.key === 'Escape' && open) { event.preventDefault(); event.stopPropagation(); close(); }
  }}>
    <div className="task-nav">
      <button ref={trigger} type="button" className={section === 'tasks' ? 'active' : ''} aria-pressed={section === 'tasks'} aria-haspopup="menu" aria-expanded={open}
        onClick={() => { onSectionChange('tasks'); setOpen(value => !value); }}
        onKeyDown={event => { if (event.key === 'ArrowDown' || event.key === 'ArrowUp') { event.preventDefault(); onSectionChange('tasks'); setOpen(true); } }}>
        <span>待办 · {taskViews.find(([key]) => key === view)![1]}</span><span className={`nav-chevron ${open ? 'open' : ''}`} aria-hidden="true">▾</span>
      </button>
      {open && <div ref={menu} className="task-view-menu" role="menu" aria-label="待办视图" onKeyDown={event => {
        const keys = ['ArrowDown', 'ArrowUp', 'Home', 'End']; if (!keys.includes(event.key)) return;
        event.preventDefault();
        const items = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('[role="menuitemradio"]')];
        const index = items.indexOf(document.activeElement as HTMLButtonElement);
        const next = event.key === 'Home' ? 0 : event.key === 'End' ? items.length - 1 : (index + (event.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length;
        items[next]?.focus();
      }}>{taskViews.map(([key, label]) => <button type="button" key={key} role="menuitemradio" aria-checked={view === key} onClick={() => { onViewChange(key); close(); }}><span>{label}</span>{view === key && <span aria-hidden="true">✓</span>}</button>)}</div>}
    </div>
    {([['routines', '固定计划'], ['words', '英文']] as const).map(([key, label]) => <button type="button" key={key} className={section === key ? 'active' : ''} aria-pressed={section === key} onClick={() => { setOpen(false); onSectionChange(key); }}>{label}</button>)}
  </nav>;
}

export default function App() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [error, setError] = useState('');
  const [expanded, setExpanded] = useState(api.preview);
  const [taskView,setTaskView]=useState<View>('today');
  const [section,setSection]=useState<'tasks'|'routines'|'words'>('tasks');
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [animation, setAnimation] = useState<PetState>('idle');
  const [showFocus, setShowFocus] = useState(true);
  const [alerts, setAlerts] = useState<ExternalAlert[]>([]);
  const shell = useRef<HTMLDivElement>(null);
  const actionLock = useRef(false);
  const seenAlerts = useRef(new Set<string>());
  const animationTimeout = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const reportError = useCallback((message: string) => setError(message.replace(/^Error: /, '')), []);
  const typingState = useTypingReaction(snapshot?.settings.keyboardReaction ?? false, reportError);
  const animate = useCallback((state: PetState, ms = 400) => { clearTimeout(animationTimeout.current); setAnimation(state); animationTimeout.current = setTimeout(() => setAnimation('idle'), ms); }, []);
  const applyAlerts = useCallback((next: ExternalAlert[]) => {
    const hasNew = next.some(a => !seenAlerts.current.has(a.id));
    seenAlerts.current = new Set(next.map(a => a.id));
    setAlerts(next);
    if (hasNew) animate('hop', 500);
  }, [animate]);
  const reload = useCallback(async () => { try { setSnapshot(await api.getSnapshot()); setError(''); } catch (e) { reportError(String(e)); } }, [reportError]);
  useEffect(() => {
    let disposed = false; const cleanup: (() => void)[] = [];
    async function subscribe<T>(name: string, handler: (value: T) => void) { const off = await api.onEvent<T>(name, handler); if (disposed) off(); else cleanup.push(off); }
    void Promise.all([
      subscribe<Snapshot>('snapshot', setSnapshot), subscribe<string>('backend-error', reportError),
      subscribe<ExternalAlert[]>('external-alerts', applyAlerts),
      subscribe('open-settings', () => { setExpanded(true); setSettingsOpen(true); }),
    ]).then(() => {
      if (!disposed) {
        void reload();
        void api.getExternalAlerts().then(next => { if (!disposed) applyAlerts(next); }).catch(() => {});
      }
    }).catch(e => reportError(String(e)));
    return () => { disposed = true; cleanup.forEach(fn => fn()); clearTimeout(animationTimeout.current); };
  }, [reload, reportError, applyAlerts]);
  const loaded = snapshot !== null;
  useEffect(() => {
    const node = shell.current; if (!node) return;
    let handle = 0; let previous = '';
    const observer = new ResizeObserver(() => { cancelAnimationFrame(handle); handle = requestAnimationFrame(() => {
      const rect = node.getBoundingClientRect(); const width = Math.ceil(rect.width); const height = Math.ceil(rect.height);
      const key = `${width}:${height}`; if (previous !== key) { previous = key; void api.layout(width, height).catch(e => reportError(String(e))); }
    }); }); observer.observe(node); return () => { observer.disconnect(); cancelAnimationFrame(handle); };
  }, [loaded, reportError]);
  useEffect(() => { const escape = (e: KeyboardEvent) => { if (e.key === 'Escape') { setExpanded(false); setSettingsOpen(false); } }; window.addEventListener('keydown', escape); return () => window.removeEventListener('keydown', escape); }, []);
  const send = useCallback(async (action: Action): Promise<boolean> => {
    if (actionLock.current) return false; actionLock.current = true; setBusy(true);
    try { setSnapshot(await api.dispatch(action)); setError(''); if (action.op === 'toggle_task' || action.op === 'complete_focused_task' || action.op === 'confirm_drink') animate('hop'); return true; }
    catch (e) { reportError(String(e)); return false; }
    finally { actionLock.current = false; setBusy(false); }
  }, [animate, reportError]);
  const pointer = useRef<{ x: number; y: number; dragged: boolean } | null>(null);
  function beginDrag(e: React.PointerEvent) { if (e.button === 0) pointer.current = { x: e.screenX, y: e.screenY, dragged: false }; }
  function moveDrag(e: React.PointerEvent) { const p = pointer.current; if (!p || !api.desktop || p.dragged || !e.buttons) return; if (Math.hypot(e.screenX - p.x, e.screenY - p.y) > 4) { p.dragged = true; void getCurrentWindow().startDragging().catch(e => reportError(String(e))); } }
  function consumeDragged() { const dragged = Boolean(pointer.current?.dragged); pointer.current = null; return dragged; }
  function petClick() { if (consumeDragged()) return; setExpanded(v => !v); setSettingsOpen(false); }
  if (!snapshot) return <div className="app-shell loading-shell" ref={shell}><div className="connection-card"><Pet skin="pixel" size={48} /><strong>羊小隅 · Lamby</strong><p>{error || '小羊正在整理你的事情…'}</p>{error && <button className="btn-sage" onClick={() => void reload()}>重新连接</button>}</div></div>;
  const s = snapshot; const activeFocus = s.focus && showFocus && !expanded;
  // 2026-12-01：专注卡可见且专注完成时，倒数预告直接融合进专注卡内部，避免上方思想气泡双浮窗叠放。
  const inlineFocusEndPrompt = Boolean(activeFocus && s.focus && s.focus.phase === 'finished' && s.focusEndPrompt);
  const currentAlert = alerts[0] ?? null;
  // 2026-12-01：打字敲击与完成跳跃优先于喝水静态姿势，停手后自动切回端水杯提醒。
  const petState: PetState = animation !== 'idle' ? animation : typingState !== 'idle' ? typingState : s.hydration.pending ? 'cup' : 'idle';
  const skin = s.settings.skin;
  const compactMode = s.settings.compactMode === 'capsule' && !expanded ? 'capsule' : 'pet';
  const alertMeta = currentAlert ? [currentAlert.context?.trim(), clock(currentAlert.createdAt)].filter(Boolean).join(' · ') : '';
  const openSettings = () => { setExpanded(true); setSettingsOpen(true); };
  return <div className={`app-shell skin-${skin} mode-${compactMode} ${api.preview ? 'browser-preview' : ''}`} ref={shell} onContextMenu={e => { e.preventDefault(); openSettings(); }}>
    {api.preview && <div className="preview-label">只读外观预览 · 数据操作请在桌面端使用</div>}
    {error && <div className="error-banner" role="alert"><span>{error}</span><button className="icon-btn" aria-label="关闭提示" onClick={() => setError('')}>×</button></div>}
    {s.focusEndPrompt && !inlineFocusEndPrompt && <div className="pet-bubble external-alert-bubble blocked focus-end-bubble" role="alert">
      <div className="alert-head">
        <span className="alert-source blocked">专注结束</span>
        <strong className="alert-title">{Math.max(1, s.focusEndPrompt.remainingSeconds)} 秒后{s.focusEndPrompt.mode === 'lock_screen' ? '强制锁屏' : '进入全屏休息'}</strong>
      </div>
      {s.focusEndPrompt.taskTitle && <div className="alert-body">{s.focusEndPrompt.taskTitle}</div>}
      <div className="alert-actions">
        <button type="button" className="btn-ghost" disabled={busy} onClick={() => void send({ op: 'extend_focus', minutes: 5 })}>延后 5 分钟</button>
        <button type="button" className="btn-sage" disabled={busy} onClick={() => void send({ op: 'trigger_focus_end_now' })}>{s.focusEndPrompt.mode === 'lock_screen' ? '立即锁屏' : '立即休息'}</button>
        <button type="button" className="btn-ghost" disabled={busy} onClick={() => void send({ op: 'dismiss_focus_end_prompt' })}>跳过</button>
      </div>
      <BubbleTrail status="blocked" />
    </div>}
    {!s.focusEndPrompt && s.hydration.pending && <div className="pet-bubble" role="status"><span>喝口水吧</span><button className="btn-sage" disabled={busy} onClick={() => void send({ op: 'confirm_drink' })}>喝过啦</button><button className="btn-ghost" disabled={busy} onClick={() => void send({ op: 'snooze_drink' })}>稍后</button><BubbleTrail /></div>}
    {!s.focusEndPrompt && !s.hydration.pending && currentAlert && <div className={`pet-bubble external-alert-bubble ${currentAlert.status}`} role="status">
      <div className="alert-head">
        <span className={`alert-source ${currentAlert.status}`}>{sourceLabels[currentAlert.source] ?? currentAlert.source}</span>
        <strong className="alert-title">{alertHeading(currentAlert)}</strong>
        {alerts.length > 1 && <span className="alert-count">1/{alerts.length}</span>}
      </div>
      {currentAlert.body && <div className="alert-body">{currentAlert.body}</div>}
      <div className="alert-foot">
        {alertMeta ? <span className="alert-meta">{alertMeta}</span> : <span />}
        <div className="alert-actions">
          {currentAlert.terminalId && <button type="button" className="btn-sage" disabled={busy} onClick={() => void api.focusExternalAlert(currentAlert.id, currentAlert.terminalId!).then(applyAlerts).catch(e => reportError(String(e)))}>去看看</button>}
          <button type="button" className="btn-ghost" disabled={busy} onClick={() => void api.dismissExternalAlert(currentAlert.id).then(applyAlerts).catch(e => reportError(String(e)))}>知道了</button>
        </div>
      </div>
      <BubbleTrail status={currentAlert.status} />
    </div>}
    {!s.focusEndPrompt && !s.hydration.pending && !currentAlert && s.reminder && <div className="pet-bubble reminder-bubble" role="status"><span>{s.reminder.title}</span><div><button className="btn-sage" disabled={busy} onClick={async()=>{const kind=s.reminder?.kind;const section=kind==='vocabulary'?'words':'tasks';if(await send({op:'dismiss_reminder',snooze:false})){setSection(section);if(section==='tasks')setTaskView(kind==='task_upcoming'?'upcoming':'today');setExpanded(true);setSettingsOpen(false);}}}>去看看</button><button className="btn-ghost" disabled={busy} onClick={()=>void send({op:'dismiss_reminder',snooze:true})}>稍后</button><button className="icon-btn" aria-label="忽略这次提醒" disabled={busy} onClick={()=>void send({op:'dismiss_reminder',snooze:false})}>×</button></div><BubbleTrail /></div>}
    {activeFocus && s.focus ? <FocusBar focus={s.focus} focusEndPrompt={s.focusEndPrompt} skin={skin} defaultFocusEndAction={s.settings.focusEndAction} typingState={typingState} send={send} busy={busy} onOpen={() => { if (!consumeDragged()) setExpanded(true); }} onDragStart={beginDrag} onDragMove={moveDrag} /> : <div className="pet-wrapper">
      {s.settings.compactMode === 'capsule' && !expanded ? <button className="lamby-collapsed" onPointerDown={beginDrag} onPointerMove={moveDrag} onClick={petClick} aria-label="展开待办" title="点击展开 · 按住拖动 · 右键设置"><Pet skin={skin} state={petState} size={skin === 'pixel' ? 28 : 30} /><span className="capsule-label">待办</span><span className="badge-count">{s.views.today.length}</span></button> : <button className={`pet-sprite-btn ${skin === 'bongo' ? 'bongo-button' : ''}`} onPointerDown={beginDrag} onPointerMove={moveDrag} onClick={petClick} aria-label="小羊：展开或收起待办" title="点击展开 · 按住拖动 · 右键设置"><Pet skin={skin} state={petState} size={skin === 'pixel' ? 52 : 128} /></button>}
    </div>}
    {!expanded && !activeFocus && s.focus && <button className="focus-return btn-ghost" onClick={() => setShowFocus(true)}>回到计时</button>}
    {activeFocus && <button className="focus-return btn-ghost" onClick={() => setShowFocus(false)}>收起计时</button>}
    {expanded && <section className="lamby-panel" aria-label="羊小隅待办面板"><header className="panel-header" title="按住拖动窗口" onPointerDown={e => { if (!(e.target as HTMLElement).closest('button')) beginDrag(e); }} onPointerMove={moveDrag}><div className="brand-group"><span className="brand-title">羊小隅</span><span className="brand-sub">Lamby</span></div><div className="window-actions"><button className="mode-switch-pill" title="切换桌宠 / 胶囊" onClick={async () => { if (await send({ op: 'save_settings', settings: { ...s.settings, compactMode: s.settings.compactMode === 'pet' ? 'capsule' : 'pet' } })) { setExpanded(false); setSettingsOpen(false); } }}>{s.settings.compactMode === 'pet' ? '切换胶囊' : '切换桌宠'}</button><button className={`icon-btn ${settingsOpen ? 'active' : ''}`} aria-label={settingsOpen ? '返回待办' : '打开设置'} title={settingsOpen ? '返回待办' : '设置与切换小羊'} onClick={() => setSettingsOpen(v => !v)}>{settingsOpen ? '←' : '⚙'}</button><button className="icon-btn" aria-label="收起面板" onClick={() => { setExpanded(false); setSettingsOpen(false); }}>×</button></div></header>{settingsOpen ? <SettingsPanel snapshot={s} send={send} onSnapshot={setSnapshot} onError={reportError} /> : <><TaskNavigation section={section} view={taskView} onSectionChange={setSection} onViewChange={setTaskView}/>{section==='tasks'?<TaskPanel key={taskView} view={taskView} onViewChange={setTaskView} snapshot={s} send={send} busy={busy} onFocus={() => { setExpanded(false); setShowFocus(true); }} />:section==='routines'?<RoutinePanel snapshot={s} send={send} busy={busy}/>:<VocabularyPanel snapshot={s} send={send} busy={busy} onError={reportError}/>}</>}</section>}
  </div>;
}
