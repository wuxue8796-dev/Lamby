// 2026-12-03：纯离线 WebAudio 极克制轻柔提示音，零外部音频资源，免打扰时自动静默。
export type ChimeKind = 'done' | 'blocked' | 'focus';

type AudioContextCtor = typeof AudioContext;

let sharedCtx: AudioContext | null = null;

function getAudioContext(): AudioContext | null {
  if (typeof window === 'undefined') return null;
  const Ctor = (window.AudioContext || (window as unknown as { webkitAudioContext?: AudioContextCtor }).webkitAudioContext);
  if (!Ctor) return null;
  try {
    if (!sharedCtx || sharedCtx.state === 'closed') {
      sharedCtx = new Ctor();
    }
    if (sharedCtx.state === 'suspended') {
      void sharedCtx.resume().catch(() => {});
    }
    return sharedCtx;
  } catch {
    return null;
  }
}

function scheduleTone(ctx: AudioContext, freq: number, startOffset: number, duration: number, peakGain: number) {
  const now = ctx.currentTime + startOffset;
  const osc = ctx.createOscillator();
  const gain = ctx.createGain();
  osc.type = 'sine';
  osc.frequency.setValueAtTime(freq, now);
  gain.gain.setValueAtTime(0.0001, now);
  gain.gain.exponentialRampToValueAtTime(peakGain, now + 0.015);
  gain.gain.exponentialRampToValueAtTime(0.0001, now + duration);
  osc.connect(gain);
  gain.connect(ctx.destination);
  osc.start(now);
  osc.stop(now + duration + 0.02);
}

// 2026-12-03：根据提醒语义播放不同柔和音程（done 轻柔上扬双音、blocked 暖色提醒音、focus 舒缓木琴双音）。
export function playChime(kind: ChimeKind): void {
  const ctx = getAudioContext();
  if (!ctx) return;
  try {
    if (kind === 'done') {
      scheduleTone(ctx, 587.33, 0, 0.16, 0.055);
      scheduleTone(ctx, 880.0, 0.11, 0.24, 0.06);
    } else if (kind === 'blocked') {
      scheduleTone(ctx, 523.25, 0, 0.15, 0.065);
      scheduleTone(ctx, 659.25, 0.16, 0.2, 0.065);
    } else {
      scheduleTone(ctx, 440.0, 0, 0.2, 0.05);
      scheduleTone(ctx, 659.25, 0.14, 0.28, 0.055);
    }
  } catch {
    // 忽略受限环境下的音频播放异常，不影响核心交互。
  }
}
