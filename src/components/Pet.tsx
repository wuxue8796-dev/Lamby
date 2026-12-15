// 2026-12-14：将打字联动下沉至 PetStage / FocusPet 局部组件避免整页重渲染；修正 bongo 专注陪伴态（lying）不误显鼻涕泡瞌睡帧。
// 2026-12-04：抽取共享撒花粒子层 PetConfetti，支持 burstKey 强制重播，并在桌宠、胶囊与专注条复用。
// 2026-12-03：新增 celebrate（举蹄欢呼）与 sleepy（敲键盘打瞌睡）两张同画风动作帧，并与 PetAgentMood 共享挂件联动。
// 2026-11-30：两套原型素材统一入口，所有界面共用同一形象偏好。
import { useCallback, useEffect, useRef, useState } from 'react';
import { getLambySVG } from '../lib/pixel';
import { tr } from '../lib/i18n';
import type { AgentActivity, CustomSkin, DockEdge, Language, Skin } from '../lib/types';
import { useTypingReaction, type TypingState } from '../lib/useTypingReaction';
const bongoFrames = {
  idle: '/pets/lamby_idle.png',
  tapL: '/pets/lamby_tapL.png',
  tapR: '/pets/lamby_tapR.png',
  cup: '/pets/lamby_cup.png',
  celebrate: '/pets/lamby_celebrate.png',
  sleepy: '/pets/lamby_sleepy.png',
};
let framesPreloaded = false;
export type PetState = 'idle' | 'tapL' | 'tapR' | 'cup' | 'hop' | 'celebrate' | 'sleepy' | 'lying' | 'stretch';
export function Pet({ skin, state = 'idle', size = 104, customSkins }: { skin: Skin; state?: PetState; size?: number; customSkins?: CustomSkin[] }) {
  useEffect(() => {
    if (skin === 'bongo' && !framesPreloaded) {
      framesPreloaded = true;
      Object.values(bongoFrames).forEach(src => { const image = new Image(); image.src = src; });
    }
  }, [skin]);
  if (skin === 'pixel') {
    const pixelState = state === 'tapL' || state === 'tapR' ? 'idle' : state === 'celebrate' ? 'hop' : state === 'sleepy' ? 'lying' : state;
    return <span className="pet-art pixel-art" role="img" aria-label="像素小羊" dangerouslySetInnerHTML={{ __html: getLambySVG(pixelState, size) }} />;
  }
  const custom = skin.startsWith('custom:') ? customSkins?.find(c => c.id === skin) : undefined;
  const frames = custom ? custom.frames : bongoFrames;
  // 2026-12-14：敲键盘小羊专注陪伴态（lying）保持清醒守在键盘前（idle），仅真正打瞌睡/离开（sleepy）才显示鼻涕泡瞌睡帧。
  const frame: keyof typeof bongoFrames =
    state === 'tapL' ? 'tapL'
      : state === 'tapR' ? 'tapR'
        : state === 'cup' ? 'cup'
          : state === 'celebrate' ? 'celebrate'
            : state === 'sleepy' ? 'sleepy'
              : 'idle';
  const motionCls = state === 'hop' ? 'lamby-hop' : state === 'celebrate' ? 'pet-celebrate' : state === 'sleepy' ? 'pet-sleepy' : state === 'stretch' ? 'pet-stretch' : '';
  return <img className={`pet-art bongo-art ${motionCls}`} src={frames[frame]} width={size} height={Math.round(size * 110 / 128)} alt={custom ? custom.name : '敲键盘小羊'} draggable={false} />;
}

// 2026-12-14：专注条小羊局部槽位，独自订阅打字联动，避免每次敲键触发 FocusBar 与 App 重渲染。
export function FocusPet({
  skin,
  customSkins,
  focusKind,
  focusPhase,
  celebrating,
  celebrateKey,
  keyboardReaction,
  typingStateOverride,
  onError,
}: {
  skin: Skin;
  customSkins?: CustomSkin[];
  focusKind: 'focus' | 'break';
  focusPhase: 'running' | 'paused' | 'finished';
  celebrating: boolean;
  celebrateKey: number;
  keyboardReaction: boolean;
  typingStateOverride?: TypingState;
  onError?: (message: string) => void;
}) {
  const noop = useCallback(() => {}, []);
  const liveTyping = useTypingReaction(typingStateOverride === undefined && keyboardReaction, onError ?? noop);
  const typingState = typingStateOverride ?? liveTyping;
  const finished = focusPhase === 'finished';
  const paused = focusPhase === 'paused';
  const petState: PetState = celebrating
    ? 'celebrate'
    : focusKind === 'break'
      ? (finished || paused ? 'idle' : 'stretch')
      : finished
        ? 'idle'
        : typingState !== 'idle'
          ? typingState
          : paused
            ? 'idle'
            : 'lying';
  return (
    <span className="focus-pet-slot">
      <Pet skin={skin} customSkins={customSkins} state={petState} size={skin === 'pixel' ? 36 : 44} />
      {celebrating && <PetConfetti burstKey={celebrateKey} compact />}
    </span>
  );
}

// 2026-12-14：桌面小羊/胶囊独立舞台，收敛打字联动、悬停探出与浏览器本地瞌睡计时，彻底隔离高频重渲染。
export function PetStage({
  skin,
  customSkins,
  compactMode,
  expanded,
  hasFocus,
  isBreakRunning,
  focusRemainingMin,
  hydrationPending,
  dndActive,
  systemSleepy,
  awayActive,
  desktop,
  edgePeekEnabled,
  dockEdge,
  dockMinimized = false,
  hasBubble,
  keyboardReaction,
  activityTick,
  animation,
  celebrating,
  celebrateKey,
  agentActivity,
  hasBlocked,
  todayCount,
  statusSummary,
  lang,
  onError,
  onHitRegionChange,
  onDockReveal,
  onDockCollapse,
  onOpenLiveAgents,
  onPointerDown,
  onPointerMove,
  onClick,
}: {
  skin: Skin;
  customSkins?: CustomSkin[];
  compactMode: 'pet' | 'capsule';
  expanded: boolean;
  hasFocus: boolean;
  isBreakRunning: boolean;
  focusRemainingMin?: number | null;
  hydrationPending: boolean;
  dndActive: boolean;
  systemSleepy: boolean;
  awayActive: boolean;
  desktop: boolean;
  edgePeekEnabled: boolean;
  dockEdge: DockEdge;
  dockMinimized?: boolean;
  hasBubble: boolean;
  keyboardReaction: boolean;
  activityTick: number;
  animation: PetState;
  celebrating: boolean;
  celebrateKey: number;
  agentActivity: AgentActivity;
  hasBlocked: boolean;
  todayCount: number;
  statusSummary?: string;
  lang: Language;
  onError: (message: string) => void;
  onHitRegionChange?: () => void;
  onDockReveal?: () => void;
  onDockCollapse?: () => void;
  onOpenLiveAgents?: () => void;
  onPointerDown: (e: React.PointerEvent) => void;
  onPointerMove: (e: React.PointerEvent) => void;
  onClick: () => void;
}) {
  const typingState = useTypingReaction(keyboardReaction, onError);
  const [idleSleepy, setIdleSleepy] = useState(false);
  const autoDockTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  useEffect(() => () => clearTimeout(autoDockTimer.current), []);

  // 2026-12-03：连续 3 分钟无按键/交互且无专注与活跃 Agent 时，小羊自动进入打瞌睡状态，任意交互立即唤醒。
  useEffect(() => {
    if (typingState !== 'idle' || expanded || hasFocus || agentActivity.workingCount > 0 || hasBlocked || celebrating) {
      setIdleSleepy(false);
      return;
    }
    const timer = setTimeout(() => setIdleSleepy(true), 180_000);
    return () => clearTimeout(timer);
  }, [typingState, expanded, hasFocus, agentActivity.workingCount, hasBlocked, celebrating, activityTick]);

  // 2026-12-14：桌面端统一采用后端系统空闲/离开态（systemSleepy || awayActive），离开满阈值不再突兀醒来；单测/浏览器回退本地 3 分钟计时。
  const effectiveSleepy = !expanded && !hasFocus && agentActivity.workingCount === 0 && !hasBlocked && !celebrating && typingState === 'idle'
    && (desktop ? (systemSleepy || awayActive) : (systemSleepy || awayActive || idleSleepy));

  // 2026-12-14：优先级：打字敲击 > 完成庆祝 > 瞬态动作 > 喝水待确认 > 休息伸懒腰 > 打瞌睡/离开 > 清醒待机。
  const petState: PetState = typingState !== 'idle'
    ? typingState
    : celebrating
      ? 'celebrate'
      : animation !== 'idle'
        ? animation
        : hydrationPending && !dndActive
          ? 'cup'
          : isBreakRunning
            ? 'stretch'
            : effectiveSleepy
              ? 'sleepy'
              : 'idle';

  // 2026-12-15：贴边磁吸收缩/展开后同步更新点击穿透矩形。
  useEffect(() => {
    onHitRegionChange?.();
    const t = setTimeout(() => onHitRegionChange?.(), 260);
    return () => clearTimeout(t);
  }, [dockMinimized, dockEdge, compactMode, skin, onHitRegionChange]);

  const baseHint = tr(lang, '点击展开 · 按住拖动 · 右键设置', 'Click to expand · Drag to move · Right-click for settings');
  const fullTitle = statusSummary ? `${statusSummary} · ${baseHint}` : baseHint;

  // 2026-12-15：腾讯电脑管家式三边磁吸小 Icon——聚焦小羊大头萌脸特写 + 头像角标微状态点，半透磨砂圆耳零遮挡，点击展开完整小羊。
  if (dockMinimized && dockEdge) {
    const dockHint = statusSummary
      ? `${statusSummary} · ${tr(lang, '点击展开完整小羊 · 拖离边缘还原', 'Click to reveal Lamby · Drag away to undock')}`
      : tr(lang, '点击展开完整小羊 · 拖离边缘还原', 'Click to reveal Lamby · Drag away to undock');
    const isWorking = agentActivity.workingCount > 0;
    return (
      <div className={`pet-wrapper edge-dock-wrap dock-${dockEdge}`}>
        <button
          type="button"
          className={`edge-dock-tab dock-${dockEdge} ${focusRemainingMin ? 'has-timer' : ''} ${hasBlocked ? 'is-blocked' : isWorking ? 'is-working' : ''}`}
          data-hit-target="box"
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onClick={onDockReveal}
          aria-label={tr(lang, '展开贴边小羊', 'Expand docked Lamby')}
          title={dockHint}
        >
          <span className={`edge-dock-avatar ${skin === 'pixel' ? 'is-pixel' : 'is-face-crop'}`}>
            <span className="edge-dock-avatar-clip">
              <Pet skin={skin} customSkins={customSkins} state={petState} size={skin === 'pixel' ? 24 : 30} />
            </span>
            {hasBlocked ? (
              <span className="edge-dock-dot blocked" aria-hidden="true">!</span>
            ) : isWorking ? (
              <span className="edge-dock-dot working" aria-hidden="true">
                {agentActivity.workingCount > 1 ? agentActivity.workingCount : ''}
              </span>
            ) : dndActive ? (
              <span className="edge-dock-dot dnd" aria-hidden="true">🌙</span>
            ) : null}
          </span>
          {focusRemainingMin ? (
            <span className="edge-dock-timer" aria-hidden="true">{focusRemainingMin}m</span>
          ) : null}
        </button>
      </div>
    );
  }

  const canRetractToEdge = Boolean(edgePeekEnabled && dockEdge && !expanded && !hasBubble && onDockCollapse);

  return (
    <div
      className={`pet-wrapper ${canRetractToEdge ? `dock-revealed-${dockEdge}` : ''}`}
      onPointerEnter={() => { clearTimeout(autoDockTimer.current); }}
      onPointerLeave={() => {
        clearTimeout(autoDockTimer.current);
        if (canRetractToEdge) {
          autoDockTimer.current = setTimeout(() => onDockCollapse?.(), 4500);
        }
      }}
    >
      {compactMode === 'capsule' && !expanded ? (
        <button
          className="lamby-collapsed"
          data-hit-target="box"
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onClick={onClick}
          aria-label={tr(lang, '展开待办', 'Expand tasks')}
          title={fullTitle}
        >
          <span className="capsule-pet-slot">
            <Pet skin={skin} customSkins={customSkins} state={petState} size={skin === 'pixel' ? 28 : 30} />
            {celebrating && <PetConfetti burstKey={celebrateKey} compact />}
          </span>
          <span className="capsule-label">{dndActive ? tr(lang, '免打扰', 'Muted') : tr(lang, '待办', 'Tasks')}</span>
          <span className="badge-count">{todayCount}</span>
        </button>
      ) : (
        <button
          className={`pet-sprite-btn ${skin !== 'pixel' ? 'bongo-button' : ''}`}
          data-hit-target={skin === 'pixel' ? 'box' : 'pet'}
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onClick={onClick}
          aria-label={tr(lang, '小羊：展开或收起待办', 'Lamby: toggle panel')}
          title={fullTitle}
        >
          <Pet skin={skin} customSkins={customSkins} state={petState} size={skin === 'pixel' ? 52 : 128} />
          <PetAgentMood
            activity={agentActivity}
            hasBlocked={hasBlocked}
            celebrating={celebrating}
            celebrateKey={celebrateKey}
            dndActive={dndActive}
            sleepy={petState === 'sleepy'}
            lang={lang}
            onOpenLiveAgents={onOpenLiveAgents}
          />
        </button>
      )}
    </div>
  );
}

// 2026-12-04：统一撒花粒子层，8 颗柔和彩纸按 burstKey 重播，避免连续完成任务时停在动画末帧。
export function PetConfetti({ burstKey, compact = false }: { burstKey: number; compact?: boolean }) {
  return (
    <span key={burstKey} className={`pet-confetti ${compact ? 'compact' : ''}`} aria-hidden="true">
      <i className="c1" />
      <i className="c2" />
      <i className="c3" />
      <i className="c4" />
      <i className="c5" />
      <i className="c6" />
      <i className="c7" />
      <i className="c8" />
    </span>
  );
}

// 2026-12-03：小羊 Agent 专属微状态与瞌睡 zZz 叠加层（月亮 🌙 严格专属免打扰，自然打瞌睡改用右上角飘浮 zZz 避免语义冲突）。
export function PetAgentMood({ activity, hasBlocked, celebrating, celebrateKey = 0, dndActive, sleepy = false, lang = 'zh', onOpenLiveAgents }: {
  activity: AgentActivity;
  hasBlocked: boolean;
  celebrating: boolean;
  celebrateKey?: number;
  dndActive: boolean;
  sleepy?: boolean;
  lang?: Language;
  onOpenLiveAgents?: () => void;
}) {
  const appsText = activity.workingApps.join(' · ');
  const workingTitle = lang === 'en'
    ? `${activity.workingCount} agent${activity.workingCount > 1 ? 's' : ''} working${appsText ? `: ${appsText}` : ''}${onOpenLiveAgents ? ' · Click for live list' : ''}`
    : `${activity.workingCount} 个 Agent 运行中${appsText ? `：${appsText}` : ''}${onOpenLiveAgents ? ' · 点击查看进行中任务' : ''}`;

  return (
    <>
      {celebrating && <PetConfetti burstKey={celebrateKey} />}
      {dndActive ? (
        <span
          className="pet-dnd-badge"
          aria-label={tr(lang, '免打扰中', 'Do Not Disturb active')}
          title={tr(lang, '会议免打扰中（已静音提醒）', 'DND active (reminders muted)')}
        >
          🌙
        </span>
      ) : hasBlocked ? (
        <span
          className="pet-blocked-exclaim"
          aria-label={tr(lang, 'AI 等待确认', 'Agent waiting for approval')}
          title={tr(lang, '有 AI Agent 等待你的审批确认', 'An AI Agent needs your approval')}
        >
          !
        </span>
      ) : activity.workingCount > 0 ? (
        <span
          className={`pet-working-badge ${activity.workingCount > 1 ? 'has-count' : ''} ${onOpenLiveAgents ? 'interactive' : ''}`}
          role={onOpenLiveAgents ? 'button' : undefined}
          tabIndex={onOpenLiveAgents ? 0 : undefined}
          aria-label={workingTitle}
          title={workingTitle}
          onClick={onOpenLiveAgents ? e => { e.stopPropagation(); onOpenLiveAgents(); } : undefined}
          onKeyDown={onOpenLiveAgents ? e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); e.stopPropagation(); onOpenLiveAgents(); } } : undefined}
        >
          <span className="pet-working-dot" aria-hidden="true" />
          {activity.workingCount > 1 && <span className="pet-working-num">{activity.workingCount}</span>}
        </span>
      ) : sleepy ? (
        <span
          className="pet-sleepy-zzz"
          aria-label={tr(lang, '打瞌睡中', 'Dozing off')}
          title={tr(lang, '小羊敲着键盘睡着了（按任意键唤醒）', 'Lamby dozed off at the keyboard (type any key to wake)')}
        >
          <i className="z1">z</i>
          <i className="z2">Z</i>
          <i className="z3">z</i>
        </span>
      ) : null}
    </>
  );
}
