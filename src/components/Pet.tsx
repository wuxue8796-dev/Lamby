// 2026-12-04：抽取共享撒花粒子层 PetConfetti，支持 burstKey 强制重播，并在桌宠、胶囊与专注条复用。
// 2026-12-03：新增 celebrate（举蹄欢呼）与 sleepy（敲键盘打瞌睡）两张同画风动作帧，并与 PetAgentMood 共享挂件联动。
// 2026-11-30：两套原型素材统一入口，所有界面共用同一形象偏好。
import { getLambySVG } from '../lib/pixel';
import { tr } from '../lib/i18n';
import type { AgentActivity, Language, Skin } from '../lib/types';
import { useEffect } from 'react';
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
export function Pet({ skin, state = 'idle', size = 104 }: { skin: Skin; state?: PetState; size?: number }) {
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
  const frame: keyof typeof bongoFrames =
    state === 'tapL' ? 'tapL'
      : state === 'tapR' ? 'tapR'
        : state === 'cup' ? 'cup'
          : state === 'celebrate' ? 'celebrate'
            : state === 'sleepy' || state === 'lying' ? 'sleepy'
              : 'idle';
  const motionCls = state === 'hop' ? 'lamby-hop' : state === 'celebrate' ? 'pet-celebrate' : state === 'sleepy' || state === 'lying' ? 'pet-sleepy' : state === 'stretch' ? 'pet-stretch' : '';
  return <img className={`pet-art bongo-art ${motionCls}`} src={bongoFrames[frame]} width={size} height={Math.round(size * 110 / 128)} alt="敲键盘小羊" draggable={false} />;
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
export function PetAgentMood({ activity, hasBlocked, celebrating, celebrateKey = 0, dndActive, sleepy = false, lang = 'zh' }: {
  activity: AgentActivity;
  hasBlocked: boolean;
  celebrating: boolean;
  celebrateKey?: number;
  dndActive: boolean;
  sleepy?: boolean;
  lang?: Language;
}) {
  const appsText = activity.workingApps.join(' · ');
  const workingTitle = lang === 'en'
    ? `${activity.workingCount} agent${activity.workingCount > 1 ? 's' : ''} working${appsText ? `: ${appsText}` : ''}`
    : `${activity.workingCount} 个 Agent 运行中${appsText ? `：${appsText}` : ''}`;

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
          className="pet-working-badge"
          aria-label={workingTitle}
          title={workingTitle}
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
