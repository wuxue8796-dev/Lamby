// 2026-12-03：全屏柔光休息遮罩接入中英文双语，保留长按 3 秒紧急退出与预览关闭。
// 2026-12-01：专注结束后全屏柔光休息遮罩，由后端休息倒计时驱动，支持长按 3 秒紧急退出或预览一键关闭。
import { useCallback, useEffect, useRef, useState } from 'react';
import * as api from '../lib/api';
import { timer } from '../lib/format';
import { tr } from '../lib/i18n';
import type { Language, Snapshot, TickState } from '../lib/types';
import { Pet } from './Pet';

const HOLD_MS = 3000;

export function BreakOverlay({ preview = false }: { preview?: boolean }) {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [holdProgress, setHoldProgress] = useState(0);
  const [holding, setHolding] = useState(false);
  const [exiting, setExiting] = useState(false);
  const holdTimer = useRef<ReturnType<typeof setInterval> | undefined>(undefined);
  const holdStart = useRef(0);

  useEffect(() => {
    let disposed = false;
    const cleanups: (() => void)[] = [];
    void Promise.all([
      api.onEvent<Snapshot>('snapshot', next => {
        if (!disposed) setSnapshot(next);
      }),
      // 2026-12-15：同步订阅轻量 tick-state，确保全屏休息遮罩每秒倒计时与主窗口一致。
      api.onEvent<TickState>('tick-state', tick => {
        if (!disposed) {
          setSnapshot(prev => (prev ? { ...prev, focus: tick.focus, focusEndPrompt: tick.focusEndPrompt } : prev));
        }
      }),
    ]).then(offs => {
      if (disposed) offs.forEach(off => off());
      else cleanups.push(...offs);
    });
    void api.getSnapshot().then(next => {
      if (!disposed) setSnapshot(next);
    }).catch(() => {});
    return () => {
      disposed = true;
      cleanups.forEach(off => off());
      clearInterval(holdTimer.current);
    };
  }, []);

  const stopHold = useCallback(() => {
    clearInterval(holdTimer.current);
    holdTimer.current = undefined;
    setHolding(false);
    setHoldProgress(0);
  }, []);

  const finishEmergencyExit = useCallback(async () => {
    stopHold();
    if (exiting) return;
    setExiting(true);
    try {
      if (!preview) {
        await api.dispatch({ op: 'stop_focus' });
      }
      await api.closeBreakOverlay();
    } finally {
      setExiting(false);
    }
  }, [exiting, preview, stopHold]);

  const startHold = useCallback(() => {
    if (exiting || preview) return;
    stopHold();
    setHolding(true);
    holdStart.current = Date.now();
    holdTimer.current = setInterval(() => {
      const elapsed = Date.now() - holdStart.current;
      const ratio = Math.min(1, elapsed / HOLD_MS);
      setHoldProgress(ratio);
      if (elapsed >= HOLD_MS) {
        void finishEmergencyExit();
      }
    }, 50);
  }, [exiting, finishEmergencyExit, preview, stopHold]);

  const postponeBreak = useCallback(async () => {
    stopHold();
    if (exiting || preview) return;
    setExiting(true);
    try {
      await api.dispatch({ op: 'extend_focus', minutes: 5 });
      await api.closeBreakOverlay();
    } finally {
      setExiting(false);
    }
  }, [exiting, preview, stopHold]);

  const lang: Language = snapshot?.settings.language ?? 'zh';
  const skin = snapshot?.settings.skin ?? 'bongo';
  const activeBreak = snapshot?.focus?.kind === 'break' ? snapshot.focus : null;
  const planned = activeBreak?.plannedSeconds ?? (snapshot?.settings.breakMinutes ?? 5) * 60;
  const elapsed = activeBreak?.elapsedSeconds ?? 0;
  const remaining = Math.max(0, planned - elapsed);
  const progress = planned > 0 ? Math.min(100, (elapsed / planned) * 100) : 0;

  return (
    <main className="break-overlay-root" aria-label={tr(lang, '全屏休息遮罩', 'Full-screen break overlay')}>
      <section className="break-overlay-card">
        <Pet skin={skin} state="stretch" size={skin === 'pixel' ? 84 : 164} />
        <h1 className="break-overlay-title">{tr(lang, '休息一下吧', 'Time for a breather')}</h1>
        <p className="break-overlay-sub">
          {preview
            ? tr(lang, '全屏休息遮罩预览 · 倒计时结束后会自动恢复桌面', 'Break overlay preview · Your desktop returns automatically when the timer ends')
            : tr(lang, '离开屏幕几分钟，看看远处，活动一下肩颈', 'Step away from the screen, look into the distance, and stretch your shoulders')}
        </p>
        <output className="break-timer" aria-label={tr(lang, '休息剩余时间', 'Break remaining time')}>
          {timer(remaining)}
        </output>
        <div className="break-progress" aria-hidden="true">
          <span style={{ width: `${progress}%` }} />
        </div>
        {preview ? (
          <button
            type="button"
            className="btn-sage break-preview-close"
            onClick={() => void api.closeBreakOverlay()}
          >
            {tr(lang, '关闭预览', 'Close preview')}
          </button>
        ) : (
          <div className="break-overlay-actions">
            <button
              type="button"
              className="btn-ghost break-snooze-btn"
              disabled={exiting}
              onClick={() => void postponeBreak()}
            >
              {tr(lang, '再专注 5 分钟', 'Snooze 5 min')}
            </button>
            <button
              type="button"
              className={`hold-exit-btn ${holding ? 'holding' : ''}`}
              disabled={exiting}
              onPointerDown={startHold}
              onPointerUp={stopHold}
              onPointerLeave={stopHold}
              onPointerCancel={stopHold}
              onKeyDown={e => {
                if ((e.key === ' ' || e.key === 'Enter') && !e.repeat) {
                  e.preventDefault();
                  startHold();
                }
              }}
              onKeyUp={stopHold}
            >
              <span className="hold-exit-fill" style={{ width: `${Math.round(holdProgress * 100)}%` }} aria-hidden="true" />
              <span className="hold-exit-label">
                {exiting
                  ? tr(lang, '正在恢复桌面…', 'Restoring desktop…')
                  : holding
                    ? tr(lang, '继续按住以紧急退出…', 'Keep holding to exit…')
                    : tr(lang, '长按 3 秒紧急退出', 'Hold 3s for emergency exit')}
              </span>
            </button>
          </div>
        )}
      </section>
    </main>
  );
}
