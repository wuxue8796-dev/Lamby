// 2026-12-01：按原型方案一落地「极简小沙漏 + 悬停显分钟」与「专注结束卡内一体化融合」，去跳秒分心并消除双浮窗叠放。
// 2026-11-30：界面只显示后端计时结果，切换或收起不会重建计时器。
import { useId } from 'react';
import type { Focus, FocusEndAction, FocusEndPrompt, Send, Skin } from '../lib/types';
import { Pet } from './Pet';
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

export function FocusBar({ focus: f, focusEndPrompt = null, skin, defaultFocusEndAction = 'none', typingState = 'idle', send, busy, onOpen, onDragStart, onDragMove }: {
  focus: Focus;
  focusEndPrompt?: FocusEndPrompt | null;
  skin: Skin;
  defaultFocusEndAction?: FocusEndAction;
  typingState?: TypingState;
  send: Send;
  busy: boolean;
  onOpen: () => void;
  onDragStart?: (e: React.PointerEvent) => void;
  onDragMove?: (e: React.PointerEvent) => void;
}) {
  const finished = f.phase === 'finished';
  const remainingSeconds = Math.max(0, f.plannedSeconds - f.elapsedSeconds);
  const progress = finished ? 1 : f.plannedSeconds > 0 ? Math.min(1, f.elapsedSeconds / f.plannedSeconds) : 1;
  const ambientLabel = finished || remainingSeconds === 0 ? '已完成' : `约 ${Math.max(1, Math.ceil(remainingSeconds / 60))}m`;
  const effectiveEnd = f.kind === 'focus' ? (f.endAction ?? defaultFocusEndAction) : 'none';
  const runningLabel = f.kind === 'break'
    ? '休息中'
    : effectiveEnd === 'lock_screen'
      ? '专注中 · 到点锁屏'
      : effectiveEnd === 'overlay'
        ? '专注中 · 到点休屏'
        : '专注中';
  const prompt = finished ? focusEndPrompt : null;
  const isLockPrompt = prompt?.mode === 'lock_screen';
  const promptSeconds = prompt ? Math.max(1, prompt.remainingSeconds) : 0;
  const hintText = prompt
    ? isLockPrompt
      ? '专注完成啦 · 准备锁屏'
      : '专注完成啦 · 准备休息'
    : finished
      ? '这段计时完成啦'
      : f.interrupted
        ? '已保留进度，点击继续'
        : f.phase === 'paused'
          ? '已暂停'
          : runningLabel;

  // 2026-12-01：专注卡支持按住拖动到任意屏幕角落，避开右侧控制键与底部操作按钮防止误触。
  return <section
    className="lamby-focus"
    aria-label="专注计时"
    title="按住拖动到任意角落 · 悬停查看大约剩余时间"
    onPointerDown={e => {
      if ((e.target as HTMLElement).closest('.focus-controls, .fc-countdown-box, .focus-finish-card')) return;
      onDragStart?.(e);
    }}
    onPointerMove={onDragMove}
  >
    <div className="focus-row">
      <Pet skin={skin} state={f.kind === 'break' ? 'stretch' : finished ? 'idle' : typingState === 'idle' ? 'lying' : typingState} size={skin === 'pixel' ? 36 : 44} />
      <div className="focus-info">
        <button className="focus-task-name text-button" title={f.title} onClick={onOpen}>{f.title}</button>
        <div className="focus-hint">{hintText}</div>
      </div>
      <div className="ft-right-slot">
        <div className="ft-hourglass-btn" aria-hidden="true">
          <HourglassIcon progress={progress} running={f.phase === 'running'} />
        </div>
        <output className="ft-hover-min" aria-label="剩余时间">{ambientLabel}</output>
      </div>
      <div className="focus-controls">
        {!finished && <button className="icon-btn" disabled={busy} aria-label={f.phase === 'paused' ? '继续专注' : '暂停专注'} onClick={() => void send({ op: f.phase === 'paused' ? 'resume_focus' : 'pause_focus' })}>{f.phase === 'paused' ? '▶' : '❚❚'}</button>}
        <button className="icon-btn" disabled={busy} aria-label="结束计时" onClick={() => void send({ op: 'stop_focus' })}>■</button>
      </div>
    </div>
    {prompt && <div className="fc-countdown-box" role="alert">
      <div className="fc-countdown-head">
        <span>⏳ <strong>{promptSeconds}</strong> 秒后{isLockPrompt ? '强制锁屏' : '进入全屏休息'}…</span>
        <button type="button" className="sp-inline-link fc-skip-link" disabled={busy} onClick={() => void send({ op: 'dismiss_focus_end_prompt' })}>{isLockPrompt ? '先不锁' : '先不休'}</button>
      </div>
      <div className="fc-progress-track" aria-hidden="true">
        <div className="fc-progress-bar" style={{ width: `${Math.max(0, Math.min(100, (promptSeconds / 10) * 100))}%` }} />
      </div>
      <div className="fc-btn-row">
        <button type="button" className="btn-sage" disabled={busy} onClick={() => void send({ op: 'trigger_focus_end_now' })}>{isLockPrompt ? '立即锁屏' : '立即休息'}</button>
        <button type="button" className="btn-ghost" disabled={busy} onClick={() => void send({ op: 'extend_focus', minutes: 5 })}>延后 5m</button>
        <button type="button" className="btn-ghost" disabled={busy} onClick={() => void send({ op: 'complete_focused_task' })}>完成任务</button>
      </div>
    </div>}
    {finished && !prompt && <div className="focus-finish-card"><div className="fc-btn-row">{f.kind === 'focus' ? <><button className="btn-sage" disabled={busy} onClick={() => void send({ op: 'complete_focused_task' })}>完成任务</button><button className="btn-ghost" disabled={busy} onClick={() => void send({ op: 'continue_focus' })}>继续专注</button><button className="btn-ghost" disabled={busy} onClick={() => void send({ op: 'start_break' })}>休息一下</button></> : <button className="btn-sage" onClick={async () => { if (await send({ op: 'stop_focus' })) onOpen(); }}>回到待办</button>}</div></div>}
  </section>;
}
