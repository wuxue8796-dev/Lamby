// 2026-12-07：接入 v0.4 无感体验——自动会议免打扰提示、系统级空闲打瞌睡、贴边半隐 Peek、全局快捷键事件与零体积 WebAudio 白噪音。
// 2026-12-03：仅保留「待办」单模块时自动平铺 Tab（取消通栏下拉）；顶栏替换为极简细线 SVG（静音铃铛替代月亮）；全应用接入中英文双语。
// 2026-11-30：原型视觉迁移；面板状态与业务计时分离，两种形象共享后端。
import { useCallback, useEffect, useRef, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import * as api from './lib/api';
import type { Action, AgentActivity, AmbientSound, CustomSkin, DockEdge, ExternalAlert, HitRect, Language, Snapshot, TickState, View } from './lib/types';
import { Pet, PetStage, type PetState } from './components/Pet';
import { RoutinePanel } from './components/RoutinePanel';
import { VocabularyPanel } from './components/VocabularyPanel';
import { TaskPanel } from './components/TaskPanel';
import { FocusBar } from './components/FocusBar';
import { SettingsPanel, type SettingsTab } from './components/SettingsPanel';
import { OnboardingCard } from './components/OnboardingCard';
import { AlertHistoryPanel } from './components/AlertHistoryPanel';
import { LiveAgentsCard } from './components/LiveAgentsCard';
import { alertDuration, clock } from './lib/format';
import { getSourceLabel, getViewLabel, tr } from './lib/i18n';
import { playChime, playChimeDebounced, stopAmbientSound, syncAmbientSound } from './lib/sound';

function alertHeading(alert: ExternalAlert, lang: Language): string {
  const label = getSourceLabel(lang, alert.source);
  const prefix = `${label} `;
  if (alert.title.startsWith(prefix)) {
    const rest = alert.title.slice(prefix.length).trim();
    if (rest) return rest;
  }
  return alert.title;
}
function BubbleTrail({ status }: { status?: string }) {
  return (
    <span className={`bubble-trail ${status === 'blocked' ? 'blocked' : status === 'done' ? 'done' : ''}`} aria-hidden="true">
      <i />
      <i />
      <i />
    </span>
  );
}
// 2026-12-01：主导航合并待办筛选，upcoming 专用于展示「节日与纪念」，普通远期任务统一归入待安排。
const allTaskViews: readonly View[] = ['today', 'week', 'upcoming', 'inbox', 'done'];
type Section = 'tasks' | 'routines' | 'words';
export function TaskNavigation({ section, view, lang = 'zh', showRoutines = true, showVocabulary = true, showAnniversaries = true, onSectionChange, onViewChange }: {
  section: Section; view: View; lang?: Language; showRoutines?: boolean; showVocabulary?: boolean; showAnniversaries?: boolean; onSectionChange: (section: Section) => void; onViewChange: (view: View) => void;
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
  const visibleViews = showAnniversaries ? allTaskViews : allTaskViews.filter(key => key !== 'upcoming');
  const activeView = visibleViews.includes(view) ? view : visibleViews[0];
  const extraTabs: readonly (readonly [Section, string])[] = [
    ...(showRoutines ? [['routines', tr(lang, '固定计划', 'Routines')] as const] : []),
    ...(showVocabulary ? [['words', tr(lang, '英文', 'Vocab')] as const] : []),
  ];

  // 2026-12-03：当仅保留「待办」单模块时，自动展开为平铺 Tab 一步直达，消除通栏下拉与浮层遮挡。
  if (extraTabs.length === 0) {
    return (
      <nav ref={root} className="module-tabs flat-task-tabs" aria-label={tr(lang, '功能导航', 'Navigation')}>
        {visibleViews.map(key => (
          <button
            key={key}
            type="button"
            className={activeView === key ? 'active' : ''}
            aria-pressed={activeView === key}
            title={getViewLabel(lang, key, false)}
            onClick={() => { onSectionChange('tasks'); onViewChange(key); }}
          >
            {getViewLabel(lang, key, true)}
          </button>
        ))}
      </nav>
    );
  }

  return <nav ref={root} className="module-tabs" aria-label={tr(lang, '功能导航', 'Navigation')} onKeyDown={event => {
    if (event.key === 'Escape' && open) { event.preventDefault(); event.stopPropagation(); close(); }
  }}>
    <div className="task-nav">
      <button ref={trigger} type="button" className={section === 'tasks' ? 'active' : ''} aria-pressed={section === 'tasks'} aria-haspopup="menu" aria-expanded={open}
        onClick={() => { onSectionChange('tasks'); setOpen(value => !value); }}
        onKeyDown={event => { if (event.key === 'ArrowDown' || event.key === 'ArrowUp') { event.preventDefault(); onSectionChange('tasks'); setOpen(true); } }}>
        <span>{tr(lang, '待办', 'Tasks')} · {getViewLabel(lang, activeView, false)}</span><span className={`nav-chevron ${open ? 'open' : ''}`} aria-hidden="true">▾</span>
      </button>
      {open && <div ref={menu} className="task-view-menu" role="menu" aria-label={tr(lang, '待办视图', 'Task views')} onKeyDown={event => {
        const keys = ['ArrowDown', 'ArrowUp', 'Home', 'End']; if (!keys.includes(event.key)) return;
        event.preventDefault();
        const items = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('[role="menuitemradio"]')];
        const index = items.indexOf(document.activeElement as HTMLButtonElement);
        const next = event.key === 'Home' ? 0 : event.key === 'End' ? items.length - 1 : (index + (event.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length;
        items[next]?.focus();
      }}>{visibleViews.map(key => <button type="button" key={key} role="menuitemradio" aria-checked={activeView === key} onClick={() => { onViewChange(key); close(); }}><span>{getViewLabel(lang, key, false)}</span>{activeView === key && <span aria-hidden="true">✓</span>}</button>)}</div>}
    </div>
    {extraTabs.map(([key, label]) => <button type="button" key={key} className={section === key ? 'active' : ''} aria-pressed={section === key} onClick={() => { setOpen(false); onSectionChange(key); }}>{label}</button>)}
  </nav>;
}

export default function App() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [error, setError] = useState('');
  const [expanded, setExpanded] = useState(api.preview);
  const [taskView, setTaskView] = useState<View>('today');
  const [section, setSection] = useState<Section>('tasks');
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<SettingsTab>('appearance');
  const [historyOpen, setHistoryOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [animation, setAnimation] = useState<PetState>('idle');
  const [showFocus, setShowFocus] = useState(true);
  const [alerts, setAlerts] = useState<ExternalAlert[]>([]);
  const [alertIndex, setAlertIndex] = useState(0);
  const [alertHistory, setAlertHistory] = useState<ExternalAlert[]>([]);
  const [agentActivity, setAgentActivity] = useState<AgentActivity>({ workingCount: 0, workingApps: [], workingItems: [] });
  const [celebrating, setCelebrating] = useState(false);
  const [celebrateKey, setCelebrateKey] = useState(0);
  const [activityTick, setActivityTick] = useState(0);
  const [dockEdge, setDockEdge] = useState<DockEdge>(null);
  // 2026-12-15：贴边磁吸态默认收缩成小 Icon，点击展回完整小羊；同时支持点击绿点打开多 Agent 进行中微看板。
  const [dockRevealed, setDockRevealed] = useState(false);
  const [liveAgentsOpen, setLiveAgentsOpen] = useState(false);
  const [customSkins, setCustomSkins] = useState<CustomSkin[]>([]);
  const lastAmbientKind = useRef<Exclude<AmbientSound, 'off'>>('rain');
  const shell = useRef<HTMLDivElement>(null);
  const lastHitKey = useRef('');
  const actionLock = useRef(false);
  const seenAlerts = useRef(new Set<string>());
  const latestSnapshot = useRef<Snapshot | null>(null);
  const prevFocusPhase = useRef<string | null>(null);
  const animationTimeout = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const celebrateTimeout = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const reportError = useCallback((message: string) => setError(message.replace(/^Error: /, '')), []);
  // 2026-12-14：打字动画与悬停探出已下沉至 PetStage / FocusPet，App 不再因每次敲键重渲染整页。
  const wakeUp = useCallback(() => { setActivityTick(t => t + 1); }, []);
  const animate = useCallback((state: PetState, ms = 400) => { clearTimeout(animationTimeout.current); setAnimation(state); animationTimeout.current = setTimeout(() => setAnimation('idle'), ms); }, []);
  // 2026-12-04：统一任务完成庆祝入口，递增 celebrateKey 保证连续完成也能重新绽放撒花并保留充足视觉停留时长（2s，转眼也能看清）。
  const celebrate = useCallback((ms = 2000) => {
    clearTimeout(animationTimeout.current);
    setAnimation('idle');
    clearTimeout(celebrateTimeout.current);
    setCelebrating(true);
    setCelebrateKey(k => k + 1);
    celebrateTimeout.current = setTimeout(() => setCelebrating(false), ms);
  }, []);

  useEffect(() => {
    latestSnapshot.current = snapshot;
    const nextPhase = snapshot?.focus?.phase ?? null;
    if (prevFocusPhase.current === 'running' && nextPhase === 'finished') {
      if (snapshot?.settings.soundEnabled && !snapshot.dndActive) {
        playChime('focus');
      }
    }
    prevFocusPhase.current = nextPhase;
    if (snapshot) {
      if (snapshot.settings.ambientSound !== 'off') {
        lastAmbientKind.current = snapshot.settings.ambientSound;
      }
      if (section === 'routines' && !snapshot.settings.showRoutines) setSection('tasks');
      if (section === 'words' && !snapshot.settings.showVocabulary) setSection('tasks');
      if (taskView === 'upcoming' && !snapshot.settings.showAnniversaries) setTaskView('today');
    }
  }, [snapshot, section, taskView]);

  // 2026-12-07：同步零体积 WebAudio 专注白噪音，免打扰或离开工位期间自动平滑静音。
  const ambientKind = snapshot?.settings.ambientSound ?? 'off';
  const ambientVol = snapshot?.settings.ambientVolume ?? 35;
  const ambientFocusOnly = snapshot?.settings.ambientOnlyDuringFocus ?? true;
  const ambientDnd = snapshot?.dndActive ?? false;
  const ambientAway = snapshot?.awayActive ?? false;
  const ambientFocusRunning = Boolean(snapshot?.focus && snapshot.focus.kind === 'focus' && snapshot.focus.phase === 'running');
  useEffect(() => {
    const shouldPlay = !ambientDnd
      && !ambientAway
      && ambientKind !== 'off'
      && (ambientFocusOnly ? ambientFocusRunning : true);
    syncAmbientSound(ambientKind, ambientVol, shouldPlay);
  }, [ambientDnd, ambientAway, ambientKind, ambientVol, ambientFocusOnly, ambientFocusRunning]);

  const applyAlerts = useCallback((next: ExternalAlert[]) => {
    const fresh = next.filter(a => !seenAlerts.current.has(a.id));
    seenAlerts.current = new Set(next.map(a => a.id));
    setAlerts(next);
    setAlertIndex(idx => (next.length === 0 ? 0 : Math.min(idx, next.length - 1)));
    if (fresh.length > 0) {
      wakeUp();
      if (fresh.some(a => a.status === 'done')) {
        celebrate(2000);
      } else {
        animate('hop', 500);
      }
      const cur = latestSnapshot.current;
      if (cur?.settings.soundEnabled && !cur.dndActive) {
        // 2026-12-14：多 Agent 并发完成 3 秒提示音防抖，避免连环叮咚（紧急 blocked 不防抖）。
        playChimeDebounced(fresh.some(a => a.status === 'blocked') ? 'blocked' : 'done');
      }
    }
  }, [animate, celebrate, wakeUp]);

  const refreshSkins = useCallback(() => {
    void api.listCustomSkins?.().then(list => setCustomSkins(list)).catch(() => {});
  }, []);

  // 2026-12-14：采集所有可见交互区域的精确命中矩形并上报 Rust，使透明空白区完全点击穿透。
  const syncHitRegions = useCallback(() => {
    if (!api.desktop) return;
    const root = shell.current;
    if (!root) return;
    const passthrough = !expanded;
    if (!passthrough) {
      if (lastHitKey.current !== 'panel') {
        lastHitKey.current = 'panel';
        void api.setHitRegions?.([], false).catch(() => {});
      }
      return;
    }
    const rects: HitRect[] = [];
    root.querySelectorAll<HTMLElement>('[data-hit-target]').forEach(el => {
      const r = el.getBoundingClientRect();
      if (r.width <= 0 || r.height <= 0) return;
      if (el.dataset.hitTarget === 'pet') {
        // 敲键盘小羊 PNG 四周有透明留白，适度内收点击热区，避免小羊身旁空白挡住背后内容点击。
        const insetX = Math.round(r.width * 0.12);
        const insetTop = Math.round(r.height * 0.1);
        const insetBottom = Math.round(r.height * 0.04);
        rects.push({
          x: r.left + insetX,
          y: r.top + insetTop,
          width: Math.max(24, r.width - insetX * 2),
          height: Math.max(24, r.height - insetTop - insetBottom),
        });
      } else {
        rects.push({ x: r.left, y: r.top, width: r.width, height: r.height });
      }
    });
    const key = rects.map(r => `${Math.round(r.x)},${Math.round(r.y)},${Math.round(r.width)},${Math.round(r.height)}`).join('|');
    if (key !== lastHitKey.current) {
      lastHitKey.current = key;
      void api.setHitRegions?.(rects, true).catch(() => {});
    }
  }, [expanded]);

  const reload = useCallback(async () => { try { setSnapshot(await api.getSnapshot()); setError(''); } catch (e) { reportError(String(e)); } }, [reportError]);
  useEffect(() => {
    let disposed = false; const cleanup: (() => void)[] = [];
    async function subscribe<T>(name: string, handler: (value: T) => void) { const off = await api.onEvent<T>(name, handler); if (disposed) off(); else cleanup.push(off); }
    void Promise.all([
      subscribe<Snapshot>('snapshot', setSnapshot),
      // 2026-12-14：订阅高频轻量 tick-state 增量，原地更新计时与无感状态而不触发全量任务/词库反序列化。
      subscribe<TickState>('tick-state', tick => {
        if (disposed) return;
        setSnapshot(prev => {
          if (!prev) return prev;
          const nextWeekly = prev.weeklyStats?.length
            ? prev.weeklyStats.map(d => d.date === tick.today ? { ...d, focusSeconds: tick.todayFocusSeconds } : d)
            : prev.weeklyStats;
          return {
            ...prev,
            today: tick.today,
            focus: tick.focus,
            focusEndPrompt: tick.focusEndPrompt,
            hydration: tick.hydration,
            eyeCare: tick.eyeCare,
            reminder: tick.reminder,
            dndActive: tick.dndActive,
            autoDndActive: tick.autoDndActive,
            autoDndReason: tick.autoDndReason,
            awayActive: tick.awayActive,
            systemSleepy: tick.systemSleepy,
            stats: { ...prev.stats, focusSeconds: tick.todayFocusSeconds },
            weeklyStats: nextWeekly,
            settings: prev.settings.dndMode === tick.dndMode && prev.settings.dndUntil === tick.dndUntil
              ? prev.settings
              : { ...prev.settings, dndMode: tick.dndMode, dndUntil: tick.dndUntil },
          };
        });
      }),
      subscribe<string>('backend-error', reportError),
      subscribe<ExternalAlert[]>('external-alerts', applyAlerts),
      subscribe<ExternalAlert[]>('external-alert-history', next => { if (!disposed) setAlertHistory(next); }),
      subscribe<AgentActivity>('agent-activity', next => {
        if (disposed) return;
        setAgentActivity(next);
        if (next.workingCount === 0) setLiveAgentsOpen(false);
      }),
      subscribe<DockEdge>('dock-edge', edge => {
        if (disposed) return;
        setDockEdge(prev => {
          if (prev !== edge) setDockRevealed(false);
          return edge;
        });
      }),
      subscribe<string>('hotkey-action', action => {
        if (disposed) return;
        wakeUp();
        if (action === 'open-panel') {
          setExpanded(true); setSettingsOpen(false); setHistoryOpen(false);
        } else if (action === 'toggle-panel') {
          setExpanded(v => !v); setSettingsOpen(false); setHistoryOpen(false);
        } else if (action === 'focus-toggled') {
          setExpanded(false); setSettingsOpen(false); setHistoryOpen(false); setShowFocus(true);
        }
      }),
      subscribe('open-settings', () => { setExpanded(true); setHistoryOpen(false); setSettingsTab('appearance'); setSettingsOpen(true); }),
    ]).then(() => {
      if (!disposed) {
        void reload();
        void api.getExternalAlerts().then(next => { if (!disposed) applyAlerts(next); }).catch(() => {});
        void api.getExternalAlertHistory?.().then(next => { if (!disposed) setAlertHistory(next); }).catch(() => {});
        void api.getAgentActivity?.().then(next => { if (!disposed) setAgentActivity(next); }).catch(() => {});
        void api.getDockEdge?.().then(edge => { if (!disposed) setDockEdge(edge); }).catch(() => {});
        refreshSkins();
      }
    }).catch(e => reportError(String(e)));
    return () => { disposed = true; cleanup.forEach(fn => fn()); clearTimeout(animationTimeout.current); clearTimeout(celebrateTimeout.current); stopAmbientSound(); };
  }, [reload, reportError, applyAlerts, wakeUp, refreshSkins]);

  const loaded = snapshot !== null;
  useEffect(() => {
    const node = shell.current; if (!node) return;
    let handle = 0; let previous = '';
    const observer = new ResizeObserver(() => { cancelAnimationFrame(handle); handle = requestAnimationFrame(() => {
      const rect = node.getBoundingClientRect(); const width = Math.ceil(rect.width); const height = Math.ceil(rect.height);
      const key = `${width}:${height}`; if (previous !== key) { previous = key; void api.layout(width, height).catch(e => reportError(String(e))); }
      syncHitRegions();
    }); }); observer.observe(node); return () => { observer.disconnect(); cancelAnimationFrame(handle); };
  }, [loaded, reportError, syncHitRegions]);
  useEffect(() => {
    const frame = requestAnimationFrame(() => syncHitRegions());
    return () => cancelAnimationFrame(frame);
  }, [syncHitRegions, expanded, showFocus, alerts.length, snapshot?.focus?.phase, snapshot?.focusEndPrompt, snapshot?.hydration.pending, snapshot?.eyeCare?.pending, snapshot?.reminder?.id, error, dockEdge, dockRevealed, liveAgentsOpen]);
  useEffect(() => { const escape = (e: KeyboardEvent) => { if (e.key === 'Escape') { setExpanded(false); setSettingsOpen(false); setHistoryOpen(false); setLiveAgentsOpen(false); setDockRevealed(false); } }; window.addEventListener('keydown', escape); return () => window.removeEventListener('keydown', escape); }, []);
  const send = useCallback(async (action: Action): Promise<boolean> => {
    if (actionLock.current) return false; actionLock.current = true; setBusy(true);
    const prev = latestSnapshot.current;
    try {
      const next = await api.dispatch(action);
      setSnapshot(next); setError(''); wakeUp();
      // 2026-12-04：待办勾选完成、专注完成任务与固定计划打卡完成统一触发举蹄欢呼 + 撒花；撤销完成不触发庆祝。
      const taskCompleted = action.op === 'toggle_task' && (() => {
        const wasDone = prev?.tasks.find(t => t.id === action.id)?.completedAt != null;
        const nowDone = next.tasks.find(t => t.id === action.id)?.completedAt != null;
        return !wasDone && nowDone;
      })();
      const routineCompleted = action.op === 'routine_day' && action.status === 'completed'
        && prev?.routines.days.find(d => d.ruleId === action.id && d.date === action.date)?.status !== 'completed';
      if (taskCompleted || action.op === 'complete_focused_task' || routineCompleted) celebrate(2000);
      else if (action.op === 'confirm_drink') animate('hop', 450);
      return true;
    }
    catch (e) { reportError(String(e)); return false; }
    finally { actionLock.current = false; setBusy(false); }
  }, [animate, celebrate, reportError, wakeUp]);

  const pointer = useRef<{ x: number; y: number; dragged: boolean } | null>(null);
  function beginDrag(e: React.PointerEvent) { if (e.button === 0) pointer.current = { x: e.screenX, y: e.screenY, dragged: false }; }
  function moveDrag(e: React.PointerEvent) { const p = pointer.current; if (!p || !api.desktop || p.dragged || !e.buttons) return; if (Math.hypot(e.screenX - p.x, e.screenY - p.y) > 4) { p.dragged = true; void getCurrentWindow().startDragging().catch(e => reportError(String(e))); } }
  function consumeDragged() { const dragged = Boolean(pointer.current?.dragged); pointer.current = null; return dragged; }
  function petClick() { if (consumeDragged()) return; wakeUp(); setLiveAgentsOpen(false); setExpanded(v => { if (v) setDockRevealed(false); return !v; }); setSettingsOpen(false); setHistoryOpen(false); }
  function dockRevealClick() { if (consumeDragged()) return; wakeUp(); setDockRevealed(true); }

  if (!snapshot) return <div className="app-shell loading-shell" ref={shell}><div className="connection-card"><Pet skin="pixel" size={48} /><strong>羊小隅 · Lamby</strong><p>{error || '小羊正在整理你的事情…'}</p>{error && <button className="btn-sage" onClick={() => void reload()}>重新连接</button>}</div></div>;
  const s = snapshot;
  const lang: Language = s.settings.language ?? 'zh';
  const activeFocus = s.focus && showFocus && !expanded;
  // 2026-12-01：专注卡可见且专注完成时，倒数预告直接融合进专注卡内部，避免上方思想气泡双浮窗叠放。
  const inlineFocusEndPrompt = Boolean(activeFocus && s.focus && s.focus.phase === 'finished' && s.focusEndPrompt);
  // 2026-12-03：多条外部提醒支持翻阅，且 blocked 紧急审批提醒优先于喝水提醒展示，避免卡住等待被漏看。
  const safeAlertIndex = alerts.length > 0 ? Math.min(alertIndex, alerts.length - 1) : 0;
  const urgentBlockedAlert = alerts.find(a => a.status === 'blocked') ?? null;
  const selectedAlert = alerts[safeAlertIndex] ?? null;
  const showBlockedOverHydration = Boolean(!s.focusEndPrompt && urgentBlockedAlert && s.hydration.pending && !s.dndActive);
  const currentAlert = showBlockedOverHydration ? urgentBlockedAlert : selectedAlert;
  const showHydrationBubble = Boolean(!s.focusEndPrompt && !showBlockedOverHydration && s.hydration.pending && !s.dndActive);
  const showExternalBubble = Boolean(!s.focusEndPrompt && !showHydrationBubble && currentAlert && (!s.dndActive || currentAlert.status === 'blocked'));
  const showEyeCareBubble = Boolean(!s.focusEndPrompt && !showHydrationBubble && !showExternalBubble && s.eyeCare?.pending && !s.dndActive);
  const showReminderBubble = Boolean(!s.focusEndPrompt && !showHydrationBubble && !showExternalBubble && !showEyeCareBubble && s.reminder && !s.dndActive);

  const skin = s.settings.skin;
  const compactMode = s.settings.compactMode === 'capsule' && !expanded ? 'capsule' : 'pet';
  const alertMeta = currentAlert
    ? [
        currentAlert.context?.trim(),
        currentAlert.durationSecs ? `${tr(lang, '耗时 ', '')}${alertDuration(currentAlert.durationSecs)}` : '',
        clock(currentAlert.createdAt),
      ].filter(Boolean).join(' · ')
    : '';
  const openSettings = (tab: SettingsTab = 'appearance') => { setExpanded(true); setHistoryOpen(false); setSettingsTab(tab); setSettingsOpen(true); };
  const activeAlertPos = currentAlert ? Math.max(0, alerts.findIndex(a => a.id === currentAlert.id)) : 0;
  const showOnboarding = !s.settings.onboardingDone && !settingsOpen && !historyOpen;
  const hasBlockedAlert = alerts.some(a => a.status === 'blocked');
  const liveWorkingItems = agentActivity.workingItems ?? [];
  const showLiveAgentsCard = Boolean(liveAgentsOpen && !expanded && liveWorkingItems.length > 0);
  const hasAnyBubble = Boolean(showHydrationBubble || showExternalBubble || showEyeCareBubble || showReminderBubble || s.focusEndPrompt || showLiveAgentsCard);
  const isBreakRunning = Boolean(s.focus && s.focus.kind === 'break' && s.focus.phase === 'running');
  const focusRemainingMin = s.focus && s.focus.phase === 'running'
    ? Math.max(1, Math.ceil((s.focus.plannedSeconds - s.focus.elapsedSeconds) / 60))
    : null;
  // 2026-12-15：当开启贴边磁吸、靠屏幕左/右/顶边缘且未展开面板/气泡/临时展回时，缩为腾讯电脑管家式极简贴边小 Icon。
  const dockMinimized = Boolean(
    s.settings.edgePeek
    && dockEdge
    && !expanded
    && !activeFocus
    && !dockRevealed
    && !hasAnyBubble
    && !celebrating
    && !error,
  );
  const dndAutoReasonText = s.autoDndReason === 'mic'
    ? tr(lang, '检测到麦克风通话/会议中', 'Microphone / meeting detected')
    : s.autoDndReason?.startsWith('app:')
      ? tr(lang, `前台静默应用：${s.autoDndReason.slice(4)}`, `Quiet app: ${s.autoDndReason.slice(4)}`)
      : tr(lang, '检测到全屏演示/投屏中', 'Presentation / full-screen detected');

  // 2026-12-14：构造悬停一句话状态摘要，让用户随时清楚小羊当前为何处于专注/免打扰/瞌睡/待机态。
  const statusSummary = (() => {
    if (s.focus && s.focus.phase === 'running') {
      const remMins = Math.max(1, Math.ceil((s.focus.plannedSeconds - s.focus.elapsedSeconds) / 60));
      return s.focus.kind === 'break'
        ? tr(lang, `休息中 · 约剩 ${remMins}m`, `On break · ~${remMins}m left`)
        : tr(lang, `专注中 · 约剩 ${remMins}m`, `Focusing · ~${remMins}m left`);
    }
    if (s.dndActive) {
      return s.autoDndActive && s.settings.dndMode === 'off'
        ? `${tr(lang, '自动免打扰：', 'Auto-DND: ')}${dndAutoReasonText}`
        : tr(lang, '会议免打扰中（已静音提醒）', 'DND active (reminders muted)');
    }
    if (hasBlockedAlert) {
      return tr(lang, '有 AI Agent 等待审批确认', 'AI Agent waiting for approval');
    }
    if (agentActivity.workingCount > 0) {
      const apps = agentActivity.workingApps.join(' · ');
      return lang === 'en'
        ? `${agentActivity.workingCount} agent${agentActivity.workingCount > 1 ? 's' : ''} working${apps ? `: ${apps}` : ''}`
        : `${agentActivity.workingCount} 个 Agent 运行中${apps ? `：${apps}` : ''}`;
    }
    if (s.awayActive) return tr(lang, '离开工位中（已暂停动画与提醒）', 'Away (animations & alerts paused)');
    if (s.systemSleepy) return tr(lang, '打瞌睡中', 'Dozing off');
    if (s.settings.hydrationEnabled && !s.hydration.paused && s.hydration.nextAt) {
      return tr(lang, `下次喝水 ${clock(s.hydration.nextAt)}`, `Next water ${clock(s.hydration.nextAt)}`);
    }
    return '';
  })();

  const todayAiDoneCount = alertHistory.filter(a => a.status === 'done' && a.createdAt.slice(0, 10) === s.today).length;
  const compactPetShell = !expanded && !activeFocus && !hasAnyBubble && !error && !celebrating && !s.focus;
  const toggleFocusAmbient = () => {
    const nextSound: AmbientSound = s.settings.ambientSound === 'off' ? lastAmbientKind.current : 'off';
    void send({ op: 'save_settings', settings: { ...s.settings, ambientSound: nextSound } });
  };

  return <div className={`app-shell skin-${skin === 'pixel' ? 'pixel' : 'bongo'} mode-${compactMode} ${dockEdge ? `edge-anchor-${dockEdge}` : ''} ${dockMinimized && dockEdge ? `edge-docked dock-${dockEdge}` : compactPetShell ? 'compact-pet' : ''} ${s.awayActive ? 'away-paused' : ''} ${api.preview ? 'browser-preview' : ''}`} ref={shell} onContextMenu={e => { e.preventDefault(); openSettings(); }}>
    {api.preview && <div className="preview-label">{tr(lang, '只读外观预览 · 数据操作请在桌面端使用', 'Read-only preview · Use desktop app to save')}</div>}
    {error && <div className="error-banner" data-hit-target="box" role="alert"><span>{error}</span><button className="icon-btn" aria-label={tr(lang, '关闭提示', 'Dismiss error')} onClick={() => setError('')}>×</button></div>}
    {s.focusEndPrompt && !inlineFocusEndPrompt && <div className="pet-bubble external-alert-bubble blocked focus-end-bubble" data-hit-target="box" role="alert">
      <div className="alert-head">
        <span className="alert-source blocked">{tr(lang, '专注结束', 'Focus Done')}</span>
        <strong className="alert-title">
          {lang === 'en'
            ? `${Math.max(1, s.focusEndPrompt.remainingSeconds)}s until ${s.focusEndPrompt.mode === 'lock_screen' ? 'screen lock' : 'break overlay'}`
            : `${Math.max(1, s.focusEndPrompt.remainingSeconds)} 秒后${s.focusEndPrompt.mode === 'lock_screen' ? '强制锁屏' : '进入全屏休息'}`}
        </strong>
      </div>
      {s.focusEndPrompt.taskTitle && <div className="alert-body">{s.focusEndPrompt.taskTitle}</div>}
      <div className="alert-actions">
        <button type="button" className="btn-ghost" disabled={busy} onClick={() => void send({ op: 'extend_focus', minutes: 5 })}>{tr(lang, '延后 5 分钟', 'Snooze 5m')}</button>
        <button type="button" className="btn-sage" disabled={busy} onClick={() => void send({ op: 'trigger_focus_end_now' })}>{s.focusEndPrompt.mode === 'lock_screen' ? tr(lang, '立即锁屏', 'Lock Now') : tr(lang, '立即休息', 'Break Now')}</button>
        <button type="button" className="btn-ghost" disabled={busy} onClick={() => void send({ op: 'dismiss_focus_end_prompt' })}>{tr(lang, '跳过', 'Skip')}</button>
      </div>
      <BubbleTrail status="blocked" />
    </div>}
    {showHydrationBubble && <div className="pet-bubble" data-hit-target="box" role="status"><span>{tr(lang, '喝口水吧', 'Time for water')}</span><button className="btn-sage" disabled={busy} onClick={() => void send({ op: 'confirm_drink' })}>{tr(lang, '喝过啦', 'Done')}</button><button className="btn-ghost" disabled={busy} onClick={() => void send({ op: 'snooze_drink' })}>{tr(lang, '稍后', 'Later')}</button><BubbleTrail /></div>}
    {showExternalBubble && currentAlert && <div className={`pet-bubble external-alert-bubble ${currentAlert.status}`} data-hit-target="box" role="status">
      <div className="alert-head">
        <span className={`alert-source ${currentAlert.status}`}>{getSourceLabel(lang, currentAlert.source)}</span>
        <strong className="alert-title">{alertHeading(currentAlert, lang)}</strong>
        {alerts.length > 1 && <span className="alert-pager">
          <button type="button" className="alert-nav-btn" aria-label={tr(lang, '上一条提醒', 'Previous alert')} onClick={() => setAlertIndex(i => (i - 1 + alerts.length) % alerts.length)}>‹</button>
          <span className="alert-count">{activeAlertPos + 1}/{alerts.length}</span>
          <button type="button" className="alert-nav-btn" aria-label={tr(lang, '下一条提醒', 'Next alert')} onClick={() => setAlertIndex(i => (i + 1) % alerts.length)}>›</button>
        </span>}
      </div>
      {currentAlert.body && <div className="alert-body">{currentAlert.body}</div>}
      <div className="alert-foot">
        {alertMeta ? <span className="alert-meta">{alertMeta}</span> : <span />}
        <div className="alert-actions">
          {alerts.length > 1 && <button type="button" className="text-button alert-clear-all" disabled={busy} onClick={() => void api.dismissAllExternalAlerts?.().then(applyAlerts).catch(e => reportError(String(e)))}>{tr(lang, '全部已读', 'Clear all')}</button>}
          {(currentAlert.terminalId || currentAlert.appName) && <button type="button" className="btn-sage" disabled={busy} onClick={() => void api.focusExternalAlert(currentAlert.id, currentAlert.terminalId, currentAlert.appName, currentAlert.cwd).then(applyAlerts).catch(e => reportError(String(e)))}>{tr(lang, '去看看', 'Open')}</button>}
          <button type="button" className="btn-ghost" disabled={busy} onClick={() => void api.dismissExternalAlert(currentAlert.id).then(applyAlerts).catch(e => reportError(String(e)))}>{tr(lang, '知道了', 'Got it')}</button>
        </div>
      </div>
      <BubbleTrail status={currentAlert.status} />
    </div>}
    {showLiveAgentsCard && (
      <LiveAgentsCard
        items={liveWorkingItems}
        lang={lang}
        onFocus={item => void api.focusWorkingAgent?.(item.terminalId, item.appName, item.cwd).catch(e => reportError(String(e)))}
        onClose={() => setLiveAgentsOpen(false)}
      />
    )}
    {showEyeCareBubble && <div className="pet-bubble" data-hit-target="box" role="status"><span>{tr(lang, '远眺 20 秒，护护眼', 'Look 20ft away for 20s')}</span><button className="btn-sage" disabled={busy} onClick={() => void send({ op: 'confirm_eye_care' })}>{tr(lang, '远眺好啦', 'Done')}</button><button className="btn-ghost" disabled={busy} onClick={() => void send({ op: 'snooze_eye_care' })}>{tr(lang, '稍后', 'Later')}</button><BubbleTrail /></div>}
    {showReminderBubble && s.reminder && <div className="pet-bubble reminder-bubble" data-hit-target="box" role="status"><span>{s.reminder.title}</span><div><button className="btn-sage" disabled={busy} onClick={async () => { const kind = s.reminder?.kind; const nextSection: Section = kind === 'vocabulary' && s.settings.showVocabulary ? 'words' : 'tasks'; if (await send({ op: 'dismiss_reminder', snooze: false })) { setSection(nextSection); if (nextSection === 'tasks') setTaskView(kind === 'task_upcoming' && s.settings.showAnniversaries ? 'upcoming' : 'today'); setExpanded(true); setSettingsOpen(false); setHistoryOpen(false); } }}>{tr(lang, '去看看', 'View')}</button><button className="btn-ghost" disabled={busy} onClick={() => void send({ op: 'dismiss_reminder', snooze: true })}>{tr(lang, '稍后', 'Later')}</button><button className="icon-btn" aria-label={tr(lang, '忽略这次提醒', 'Dismiss reminder')} disabled={busy} onClick={() => void send({ op: 'dismiss_reminder', snooze: false })}>×</button></div><BubbleTrail /></div>}
    {activeFocus && s.focus ? (
      <FocusBar
        focus={s.focus}
        focusEndPrompt={s.focusEndPrompt}
        skin={skin}
        customSkins={customSkins}
        lang={lang}
        defaultFocusEndAction={s.settings.focusEndAction}
        keyboardReaction={s.settings.keyboardReaction}
        onError={reportError}
        celebrating={celebrating}
        celebrateKey={celebrateKey}
        ambientSound={s.settings.ambientSound}
        dndActive={s.dndActive}
        onToggleAmbient={toggleFocusAmbient}
        send={send}
        busy={busy}
        onOpen={() => { if (!consumeDragged()) setExpanded(true); }}
        onDragStart={beginDrag}
        onDragMove={moveDrag}
      />
    ) : (
      <PetStage
        skin={skin}
        customSkins={customSkins}
        compactMode={compactMode}
        expanded={expanded}
        hasFocus={Boolean(s.focus)}
        isBreakRunning={isBreakRunning}
        focusRemainingMin={focusRemainingMin}
        hydrationPending={s.hydration.pending}
        dndActive={s.dndActive}
        systemSleepy={s.systemSleepy}
        awayActive={s.awayActive}
        desktop={api.desktop}
        edgePeekEnabled={s.settings.edgePeek}
        dockEdge={dockEdge}
        dockMinimized={dockMinimized}
        hasBubble={hasAnyBubble}
        keyboardReaction={s.settings.keyboardReaction}
        activityTick={activityTick}
        animation={animation}
        celebrating={celebrating}
        celebrateKey={celebrateKey}
        agentActivity={agentActivity}
        hasBlocked={hasBlockedAlert}
        todayCount={s.views.today.length}
        statusSummary={statusSummary}
        lang={lang}
        onError={reportError}
        onHitRegionChange={syncHitRegions}
        onDockReveal={dockRevealClick}
        onDockCollapse={() => { setLiveAgentsOpen(false); setDockRevealed(false); }}
        onOpenLiveAgents={liveWorkingItems.length > 0 ? () => setLiveAgentsOpen(v => !v) : undefined}
        onPointerDown={beginDrag}
        onPointerMove={moveDrag}
        onClick={petClick}
      />
    )}
    {!expanded && !activeFocus && !dockMinimized && s.focus && <button className="focus-return btn-ghost" data-hit-target="box" onClick={() => setShowFocus(true)}>{tr(lang, '回到计时', 'Show timer')}</button>}
    {activeFocus && <button className="focus-return btn-ghost" data-hit-target="box" onClick={() => setShowFocus(false)}>{tr(lang, '收起计时', 'Hide timer')}</button>}
    {expanded && <section className="lamby-panel" aria-label={tr(lang, '羊小隅待办面板', 'Lamby panel')}><header className="panel-header" title={tr(lang, '按住拖动窗口', 'Drag to move window')} onPointerDown={e => { if (!(e.target as HTMLElement).closest('button')) beginDrag(e); }} onPointerMove={moveDrag}><div className="brand-group"><span className="brand-title">{lang === 'en' ? 'Lamby' : '羊小隅'}</span><span className="brand-sub">{lang === 'en' ? '羊小隅' : 'Lamby'}</span></div><div className="window-actions"><button type="button" className={`icon-btn ${s.dndActive ? 'active dnd-on' : ''}`} aria-label={s.dndActive ? tr(lang, '关闭免打扰', 'Disable Do Not Disturb') : tr(lang, '开启 1 小时免打扰', 'Mute alerts for 1 hour')} title={s.autoDndActive && s.settings.dndMode === 'off' ? `${tr(lang, '自动免打扰中：', 'Auto-DND: ')}${dndAutoReasonText}` : s.dndActive ? tr(lang, '免打扰中（已静音）· 点击关闭', 'Muted (DND) · Click to resume') : tr(lang, '会议免打扰（静音提醒 1 小时）', 'Meeting DND (mute alerts 1h)')} disabled={busy} onClick={() => void send({ op: 'set_dnd', mode: s.settings.dndMode !== 'off' ? 'off' : '1h' })}>🌙</button><button type="button" className={`icon-btn ${historyOpen ? 'active' : ''}`} aria-label={historyOpen ? tr(lang, '返回待办', 'Back to tasks') : tr(lang, 'AI 动态记录', 'AI alert history')} title={tr(lang, 'AI 动态与外部提醒记录', 'AI agent & external alert history')} onClick={() => { setSettingsOpen(false); setHistoryOpen(v => !v); }}>🫧{alertHistory.length > 0 && <span className="header-dot" aria-hidden="true" />}</button><button className="mode-switch-pill" title={tr(lang, '切换桌宠 / 胶囊', 'Switch Pet / Capsule')} onClick={async () => { if (await send({ op: 'save_settings', settings: { ...s.settings, compactMode: s.settings.compactMode === 'pet' ? 'capsule' : 'pet' } })) { setExpanded(false); setSettingsOpen(false); setHistoryOpen(false); } }}>{s.settings.compactMode === 'pet' ? tr(lang, '切换胶囊', 'Capsule') : tr(lang, '切换桌宠', 'Pet')}</button><button className={`icon-btn ${settingsOpen ? 'active' : ''}`} aria-label={settingsOpen ? tr(lang, '返回待办', 'Back to tasks') : tr(lang, '打开设置', 'Open settings')} title={settingsOpen ? tr(lang, '返回待办', 'Back to tasks') : tr(lang, '设置与切换小羊', 'Settings & skins')} onClick={() => { setHistoryOpen(false); setSettingsOpen(v => !v); }}>{settingsOpen ? '←' : '⚙'}</button><button className="icon-btn" aria-label={tr(lang, '收起面板', 'Collapse panel')} onClick={() => { setExpanded(false); setSettingsOpen(false); setHistoryOpen(false); setDockRevealed(false); }}>×</button></div></header>{showOnboarding ? <OnboardingCard snapshot={s} send={send} onError={reportError} /> : settingsOpen ? <SettingsPanel snapshot={s} customSkins={customSkins} onRefreshSkins={refreshSkins} send={send} onSnapshot={setSnapshot} onError={reportError} initialTab={settingsTab} /> : historyOpen ? <AlertHistoryPanel history={alertHistory} today={s.today} lang={lang} busy={busy} onBack={() => setHistoryOpen(false)} onFocus={item => { if (item.terminalId || item.appName) void api.focusExternalAlert(item.id, item.terminalId, item.appName, item.cwd).then(applyAlerts).catch(e => reportError(String(e))); }} onClear={() => void api.clearExternalAlertHistory?.().then(setAlertHistory).catch(e => reportError(String(e)))} onOpenIntegrations={() => openSettings('ai')} /> : <><TaskNavigation section={section} view={taskView} lang={lang} showRoutines={s.settings.showRoutines} showVocabulary={s.settings.showVocabulary} showAnniversaries={s.settings.showAnniversaries} onSectionChange={setSection} onViewChange={setTaskView} />{section === 'tasks' ? <TaskPanel key={taskView} view={taskView} onViewChange={setTaskView} snapshot={s} todayAiDoneCount={todayAiDoneCount} send={send} busy={busy} onFocus={() => { setExpanded(false); setShowFocus(true); }} /> : section === 'routines' ? <RoutinePanel snapshot={s} send={send} busy={busy} /> : <VocabularyPanel snapshot={s} send={send} busy={busy} onError={reportError} />}</>}</section>}
  </div>;
}
