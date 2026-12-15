// 2026-12-07：专注条新增零体积 WebAudio 白噪音一键快捷开关按钮。
// 2026-12-04：专注条内小羊同步支持任务完成举蹄与撒花动效。
// 2026-12-03：专注计时条接入中英文双语，保持极简沙漏与悬停约剩分钟数交互。
// 2026-12-01：按原型方案一落地「极简小沙漏 + 悬停显分钟」与「专注结束卡内一体化融合」，去跳秒分心并消除双浮窗叠放。
import { useId } from 'react';
import type { AmbientSound, CustomSkin, Focus, FocusEndAction, FocusEndPrompt, Language, Send, Skin } from '../lib/types';
import { tr } from '../lib/i18n';
import { FocusPet } from './Pet';
import { WaveIcon, WaveOffIcon } from './Icons';
import type { TypingState } from '../lib/useTypingReaction';

function HourglassIcon({ progress, running }: { progress: number; running: boolean }) {
  const uid = useId().replace(/:/g, '');
  const p = Math.max(0, Math.min(1, progress));
  const topH = (1 - p) * 6.5;
  const topY = 4.5 + (6.5 - topH);
  const botH = p * 6.5;
  const botY = 19.5 - botH;
  return (
    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <line x1="6" y1="3.5" x2="18" y2="3.5" stroke="#5D7A63" strokeWidth="1.8" strokeLinecap="round" />
      <line x1="6" y1="20.5" x2="18" y2="20.5" stroke="#5D7A63" strokeWidth="1.8" strokeLinecap="round" />
      <path d="M7.5 3.5V7.5C7.5 9.8 10.6 11.4 12 12C13.4 11.4 16.5 9.8 16.5 7.5V3.5" stroke="#6F8F76" strokeWidth="1.5" strokeLinejoin="round" />
      <path d="M7.5 20.5V16.5C7.5 14.2 10.6 12.6 12 12C13.4 12.6 16.5 14.2 16.5 16.5V20.5" stroke="#6F8F76" strokeWidth="1.5" strokeLinejoin="round" />
      <clipPath id={`hgTop_${uid}`}>
        <path d="M8.4 4H15.6V7.4C15.6 9.3 13 10.8 12 11.3C11 10.8 8.4 9.3 8.4 7.4V4Z" />
      </clipPath>
      <clipPath id={`hgBot_${uid}`}>
        <path d="M8.4 20H15.6V16.6C15.6 14.7 13 13.2 12 12.7C11 13.2 8.4 14.7 8.4 16.6V20Z" />
      </clipPath>
      <rect x="7" y={topY.toFixed(2)} width="10" height={topH.toFixed(2)} fill="rgba(111,143,118,0.22)" clipPath={`url(#hgTop_${uid})`} />
      <rect x="7" y={botY.toFixed(2)} width="10" height={botH.toFixed(2)} fill="#6F8F76" clipPath={`url(#hgBot_${uid})`} />
      {running && p > 0.02 && p < 0.98 && (
        <line x1="12" y1="12" x2="12" y2="16.5" stroke="#6F8F76" strokeWidth="1.2" strokeDasharray="1.5 1.5" />
      )}
    </svg>
  );
}

export function FocusBar({ focus: f, focusEndPrompt = null, skin, customSkins, lang = 'zh', defaultFocusEndAction = 'none', keyboardReaction = false, typingState, onError, celebrating = false, celebrateKey = 0, ambientSound = 'off', dndActive = false, onToggleAmbient, send, busy, onOpen, onDragStart, onDragMove }: {
  focus: Focus;
  focusEndPrompt?: FocusEndPrompt | null;
  skin: Skin;
  customSkins?: CustomSkin[];
  lang?: Language;
  defaultFocusEndAction?: FocusEndAction;
  keyboardReaction?: boolean;
  typingState?: TypingState;
  onError?: (message: string) => void;
  celebrating?: boolean;
  celebrateKey?: number;
  ambientSound?: AmbientSound;
  dndActive?: boolean;
  onToggleAmbient?: () => void;
  send: Send;
  busy: boolean;
  onOpen: () => void;
  onDragStart?: (e: React.PointerEvent) => void;
  onDragMove?: (e: React.PointerEvent) => void;
}) {
  const finished = f.phase === 'finished';
  const remainingSeconds = Math.max(0, f.plannedSeconds - f.elapsedSeconds);
  const progress = finished ? 1 : f.plannedSeconds > 0 ? Math.min(1, f.elapsedSeconds / f.plannedSeconds) : 1;
  const ambientLabel = finished || remainingSeconds === 0
    ? tr(lang, '已完成', 'Done')
    : lang === 'en'
      ? `~${Math.max(1, Math.ceil(remainingSeconds / 60))}m`
      : `约 ${Math.max(1, Math.ceil(remainingSeconds / 60))}m`;
  const effectiveEnd = f.kind === 'focus' ? (f.endAction ?? defaultFocusEndAction) : 'none';
  const runningLabel = f.kind === 'break'
    ? tr(lang, '休息中', 'On break')
    : effectiveEnd === 'lock_screen'
      ? tr(lang, '专注中 · 到点锁屏', 'Focusing · Lock at end')
      : effectiveEnd === 'overlay'
        ? tr(lang, '专注中 · 到点休屏', 'Focusing · Overlay at end')
        : tr(lang, '专注中', 'Focusing');
  const prompt = finished ? focusEndPrompt : null;
  const isLockPrompt = prompt?.mode === 'lock_screen';
  const promptSeconds = prompt ? Math.max(1, prompt.remainingSeconds) : 0;
  const hintText = prompt
    ? isLockPrompt
      ? tr(lang, '专注完成啦 · 准备锁屏', 'Focus done · Locking soon')
      : tr(lang, '专注完成啦 · 准备休息', 'Focus done · Break soon')
    : finished
      ? tr(lang, '这段计时完成啦', 'Session completed')
      : f.interrupted
        ? tr(lang, '已保留进度，点击继续', 'Progress saved, click to resume')
        : f.phase === 'paused'
          ? tr(lang, '已暂停', 'Paused')
          : runningLabel;

  return <section
    className="lamby-focus"
    data-hit-target="box"
    aria-label={tr(lang, '专注计时', 'Focus timer')}
    title={tr(lang, '按住拖动到任意角落 · 悬停查看大约剩余时间', 'Drag to move · Hover to see remaining minutes')}
    onPointerDown={e => {
      if ((e.target as HTMLElement).closest('.focus-controls, .fc-countdown-box, .focus-finish-card')) return;
      onDragStart?.(e);
    }}
    onPointerMove={onDragMove}
  >
    <div className="focus-row">
      <FocusPet
        skin={skin}
        customSkins={customSkins}
        focusKind={f.kind}
        focusPhase={f.phase}
        celebrating={celebrating}
        celebrateKey={celebrateKey}
        keyboardReaction={keyboardReaction}
        typingStateOverride={typingState}
        onError={onError}
      />
      <div className="focus-info">
        <button className="focus-task-name text-button" title={f.title} onClick={onOpen}>{f.title}</button>
        <div className="focus-hint">{hintText}</div>
      </div>
      <div className="ft-right-slot">
        <div className="ft-hourglass-btn" aria-hidden="true">
          <HourglassIcon progress={progress} running={f.phase === 'running'} />
        </div>
        <output className="ft-hover-min" aria-label={tr(lang, '剩余时间', 'Remaining time')}>{ambientLabel}</output>
      </div>
      <div className="focus-controls">
        {!finished && f.kind === 'focus' && onToggleAmbient && (
          <button
            type="button"
            className={`icon-btn ${ambientSound !== 'off' && !dndActive ? 'active' : ''}`}
            disabled={busy}
            aria-label={ambientSound !== 'off' ? tr(lang, '关闭专注白噪音', 'Mute focus ambient sound') : tr(lang, '开启专注白噪音', 'Enable focus ambient sound')}
            title={ambientSound !== 'off'
              ? (dndActive
                ? tr(lang, '免打扰中已静音白噪音', 'Ambient sound muted by DND')
                : tr(lang, '白噪音播放中 · 点击关闭', 'Ambient sound on · Click to mute'))
              : tr(lang, '开启专注白噪音（细雨）', 'Turn on ambient rain sound')}
            onClick={onToggleAmbient}
          >
            {ambientSound !== 'off' && !dndActive ? <WaveIcon size={13} /> : <WaveOffIcon size={13} />}
          </button>
        )}
        {!finished && <button className="icon-btn" disabled={busy} aria-label={f.phase === 'paused' ? tr(lang, '继续专注', 'Resume focus') : tr(lang, '暂停专注', 'Pause focus')} onClick={() => void send({ op: f.phase === 'paused' ? 'resume_focus' : 'pause_focus' })}>{f.phase === 'paused' ? '▶' : '❚❚'}</button>}
        <button className="icon-btn" disabled={busy} aria-label={tr(lang, '结束计时', 'Stop timer')} onClick={() => void send({ op: 'stop_focus' })}>■</button>
      </div>
    </div>
    {prompt && <div className="fc-countdown-box" role="alert">
      <div className="fc-countdown-head">
        <span>
          {lang === 'en'
            ? <>⏳ <strong>{promptSeconds}</strong>s until {isLockPrompt ? 'screen lock' : 'break overlay'}…</>
            : <>⏳ <strong>{promptSeconds}</strong> 秒后{isLockPrompt ? '强制锁屏' : '进入全屏休息'}…</>}
        </span>
        <button type="button" className="sp-inline-link fc-skip-link" disabled={busy} onClick={() => void send({ op: 'dismiss_focus_end_prompt' })}>{isLockPrompt ? tr(lang, '先不锁', 'Skip') : tr(lang, '先不休', 'Skip')}</button>
      </div>
      <div className="fc-progress-track" aria-hidden="true">
        <div className="fc-progress-bar" style={{ width: `${Math.max(0, Math.min(100, (promptSeconds / 10) * 100))}%` }} />
      </div>
      <div className="fc-btn-row">
        <button type="button" className="btn-sage" disabled={busy} onClick={() => void send({ op: 'trigger_focus_end_now' })}>{isLockPrompt ? tr(lang, '立即锁屏', 'Lock now') : tr(lang, '立即休息', 'Break now')}</button>
        <button type="button" className="btn-ghost" disabled={busy} onClick={() => void send({ op: 'extend_focus', minutes: 5 })}>{tr(lang, '延后 5m', '+5m')}</button>
        <button type="button" className="btn-ghost" disabled={busy} onClick={() => void send({ op: 'complete_focused_task' })}>{tr(lang, '完成任务', 'Done')}</button>
      </div>
    </div>}
    {finished && !prompt && <div className="focus-finish-card"><div className="fc-btn-row">{f.kind === 'focus' ? <><button className="btn-sage" disabled={busy} onClick={() => void send({ op: 'complete_focused_task' })}>{tr(lang, '完成任务', 'Done')}</button><button className="btn-ghost" disabled={busy} onClick={() => void send({ op: 'continue_focus' })}>{tr(lang, '继续专注', 'Again')}</button><button className="btn-ghost" disabled={busy} onClick={() => void send({ op: 'start_break' })}>{tr(lang, '休息一下', 'Break')}</button></> : <button className="btn-sage" onClick={async () => { if (await send({ op: 'stop_focus' })) onOpen(); }}>{tr(lang, '回到待办', 'Back to tasks')}</button>}</div></div>}
  </section>;
}
