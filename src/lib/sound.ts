// 2026-12-03：纯离线 WebAudio 极克制轻柔提示音，零外部音频资源，免打扰时自动静默。
// 2026-12-07：扩展零体积程序化专注白噪音引擎（细雨 / 暖棕噪 / 暖炉），共享同一 AudioContext 并平滑淡入淡出。
import type { AmbientSound } from './types';

export type ChimeKind = 'done' | 'blocked' | 'focus';

type AudioContextCtor = typeof AudioContext;

let sharedCtx: AudioContext | null = null;
let suspendTimer: ReturnType<typeof setTimeout> | undefined;
let chimePendingUntil = 0;
let lastExternalChimeAt = -Infinity;
const EXTERNAL_CHIME_DEBOUNCE_MS = 3000;

// 2026-12-14：无白噪音且提示音播完后自动 suspend()，彻底释放 macOS coreaudiod 活跃音频流。
function cancelIdleSuspend() {
  clearTimeout(suspendTimer);
  suspendTimer = undefined;
}

function suspendAudioContextIfIdle() {
  if (activeAmbient || activePreview) return;
  if (Date.now() < chimePendingUntil) return;
  if (sharedCtx && sharedCtx.state === 'running' && typeof sharedCtx.suspend === 'function') {
    void sharedCtx.suspend().catch(() => {});
  }
}

function scheduleIdleSuspend(delayMs: number) {
  cancelIdleSuspend();
  suspendTimer = setTimeout(() => {
    suspendTimer = undefined;
    suspendAudioContextIfIdle();
  }, delayMs);
}

function getAudioContext(): AudioContext | null {
  if (typeof window === 'undefined') return null;
  const Ctor = (window.AudioContext || (window as unknown as { webkitAudioContext?: AudioContextCtor }).webkitAudioContext);
  if (!Ctor) return null;
  try {
    cancelIdleSuspend();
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
    // 2026-12-14：最长提示音约 0.44s，留出余量至 650ms 后自动挂起空闲 AudioContext。
    chimePendingUntil = Math.max(chimePendingUntil, Date.now() + 600);
    if (!activeAmbient && !activePreview) {
      scheduleIdleSuspend(650);
    }
  } catch {
    // 忽略受限环境下的音频播放异常，不影响核心交互。
  }
}

// 2026-12-14：多 Agent 并发完成时的 3 秒提示音防抖（紧急 blocked 不受普通 done 防抖抑制）。
export function playChimeDebounced(kind: ChimeKind): boolean {
  const now = Date.now();
  if (kind !== 'blocked' && now - lastExternalChimeAt < EXTERNAL_CHIME_DEBOUNCE_MS) {
    return false;
  }
  lastExternalChimeAt = now;
  playChime(kind);
  return true;
}

// 2026-12-07：程序化合成循环白噪音缓冲（零 MP3 体积增量），通过柔和滤波呈现雨声/暖棕噪/壁炉。
interface ActiveAmbient {
  kind: Exclude<AmbientSound, 'off'>;
  source: AudioBufferSourceNode;
  masterGain: GainNode;
  lfo?: OscillatorNode;
}

let activeAmbient: ActiveAmbient | null = null;
let stopTimer: ReturnType<typeof setTimeout> | undefined;
let previewTimer: ReturnType<typeof setTimeout> | undefined;
let activePreview = false;

function buildNoiseBuffer(ctx: AudioContext, kind: Exclude<AmbientSound, 'off'>): AudioBuffer {
  const seconds = 4;
  const length = Math.max(1, Math.floor(ctx.sampleRate * seconds));
  const buffer = ctx.createBuffer(1, length, ctx.sampleRate);
  const data = buffer.getChannelData(0);

  // 固定确定性 LCG 伪随机，保证循环音色温暖柔和且跨平台一致。
  let seed = kind === 'rain' ? 1337 : kind === 'brown' ? 4242 : 9001;
  const nextRand = () => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return (seed / 0xffff_ffff) * 2 - 1;
  };

  if (kind === 'rain') {
    // Paul Kellet 粉红噪音近似，再叠加柔和雨滴稀疏波纹。
    let b0 = 0; let b1 = 0; let b2 = 0; let b3 = 0; let b4 = 0; let b5 = 0; let b6 = 0;
    for (let i = 0; i < length; i++) {
      const white = nextRand();
      b0 = 0.99886 * b0 + white * 0.0555179;
      b1 = 0.99332 * b1 + white * 0.0750759;
      b2 = 0.96900 * b2 + white * 0.1538520;
      b3 = 0.86650 * b3 + white * 0.3104856;
      b4 = 0.55000 * b4 + white * 0.5329522;
      b5 = -0.7616 * b5 - white * 0.0168980;
      data[i] = (b0 + b1 + b2 + b3 + b4 + b5 + b6 + white * 0.5362) * 0.055;
      b6 = white * 0.115926;
    }
  } else {
    // 暖棕噪（书房低鸣 / 壁炉底噪），壁炉额外叠加极克制暖火星微粒。
    let lastOut = 0;
    for (let i = 0; i < length; i++) {
      const white = nextRand();
      lastOut = (lastOut + 0.02 * white) / 1.02;
      let sample = lastOut * 2.2;
      if (kind === 'fireplace' && Math.abs(white) > 0.9965) {
        sample += white * 0.24;
      }
      data[i] = Math.max(-0.9, Math.min(0.9, sample * 0.35));
    }
  }

  // 首尾 256 采样交叉淡化，确保 4 秒无缝循环无咔哒声。
  const fade = Math.min(256, Math.floor(length / 8));
  for (let i = 0; i < fade; i++) {
    const t = i / fade;
    const endIdx = length - fade + i;
    data[endIdx] = data[endIdx] * (1 - t) + data[i] * t;
  }
  return buffer;
}

function teardownAmbientNow(suspendIfIdle = true) {
  clearTimeout(stopTimer);
  stopTimer = undefined;
  if (activeAmbient) {
    try {
      activeAmbient.source.stop();
      activeAmbient.source.disconnect();
      activeAmbient.lfo?.stop();
      activeAmbient.lfo?.disconnect();
      activeAmbient.masterGain.disconnect();
    } catch {
      // 忽略已停止节点的清理异常。
    }
    activeAmbient = null;
  }
  if (suspendIfIdle) {
    const remainingChimeMs = chimePendingUntil - Date.now();
    if (remainingChimeMs > 0) {
      scheduleIdleSuspend(remainingChimeMs + 50);
    } else {
      suspendAudioContextIfIdle();
    }
  }
}

function targetGainFor(volume: number): number {
  const clamped = Math.max(0, Math.min(100, Number.isFinite(volume) ? volume : 35));
  // 最高控制在克制的 0.22 增益，长时间佩戴耳机也不疲劳。
  return (clamped / 100) * 0.22;
}

function startAmbient(kind: Exclude<AmbientSound, 'off'>, volume: number) {
  const ctx = getAudioContext();
  if (!ctx) return;
  try {
    teardownAmbientNow(false);
    const source = ctx.createBufferSource();
    source.buffer = buildNoiseBuffer(ctx, kind);
    source.loop = true;

    const masterGain = ctx.createGain();
    masterGain.gain.setValueAtTime(0.0001, ctx.currentTime);
    masterGain.gain.setTargetAtTime(Math.max(0.0001, targetGainFor(volume)), ctx.currentTime, 0.25);

    let lastNode: AudioNode = source;
    if (kind === 'rain') {
      const highpass = ctx.createBiquadFilter();
      highpass.type = 'highpass';
      highpass.frequency.setValueAtTime(220, ctx.currentTime);
      const lowpass = ctx.createBiquadFilter();
      lowpass.type = 'lowpass';
      lowpass.frequency.setValueAtTime(980, ctx.currentTime);
      lastNode.connect(highpass);
      highpass.connect(lowpass);
      lastNode = lowpass;
    } else if (kind === 'brown') {
      const lowpass = ctx.createBiquadFilter();
      lowpass.type = 'lowpass';
      lowpass.frequency.setValueAtTime(380, ctx.currentTime);
      lastNode.connect(lowpass);
      lastNode = lowpass;
    } else {
      const lowpass = ctx.createBiquadFilter();
      lowpass.type = 'lowpass';
      lowpass.frequency.setValueAtTime(520, ctx.currentTime);
      lastNode.connect(lowpass);
      lastNode = lowpass;
    }

    let lfo: OscillatorNode | undefined;
    if (kind === 'rain' || kind === 'fireplace') {
      const swellGain = ctx.createGain();
      swellGain.gain.setValueAtTime(0.92, ctx.currentTime);
      const osc = ctx.createOscillator();
      const depth = ctx.createGain();
      osc.type = 'sine';
      osc.frequency.setValueAtTime(kind === 'rain' ? 0.14 : 0.22, ctx.currentTime);
      depth.gain.setValueAtTime(kind === 'rain' ? 0.08 : 0.12, ctx.currentTime);
      osc.connect(depth);
      depth.connect(swellGain.gain);
      lastNode.connect(swellGain);
      swellGain.connect(masterGain);
      osc.start();
      lfo = osc;
    } else {
      lastNode.connect(masterGain);
    }

    masterGain.connect(ctx.destination);
    source.start();
    activeAmbient = { kind, source, masterGain, lfo };
  } catch {
    teardownAmbientNow();
  }
}

export function stopAmbientSound(): void {
  clearTimeout(previewTimer);
  previewTimer = undefined;
  activePreview = false;
  if (!activeAmbient) {
    // 2026-12-14：即使未起播白噪音，若 AudioContext 仍处于 running 且空闲，也及时释放。
    suspendAudioContextIfIdle();
    return;
  }
  const ctx = sharedCtx;
  if (ctx && ctx.state !== 'closed') {
    try {
      activeAmbient.masterGain.gain.setTargetAtTime(0.0001, ctx.currentTime, 0.12);
      clearTimeout(stopTimer);
      stopTimer = setTimeout(() => teardownAmbientNow(true), 380);
      return;
    } catch {
      // 回退到立即停止
    }
  }
  teardownAmbientNow(true);
}

// 2026-12-07：根据当前专注/免打扰状态平滑同步白噪音，免打扰期间自动静默。
export function syncAmbientSound(kind: AmbientSound, volume: number, shouldPlay: boolean): void {
  if (activePreview) return;
  if (!shouldPlay || kind === 'off' || volume <= 0) {
    stopAmbientSound();
    return;
  }
  clearTimeout(stopTimer);
  stopTimer = undefined;
  cancelIdleSuspend();
  if (activeAmbient && activeAmbient.kind === kind && sharedCtx && sharedCtx.state !== 'closed') {
    try {
      if (sharedCtx.state === 'suspended') {
        void sharedCtx.resume().catch(() => {});
      }
      activeAmbient.masterGain.gain.setTargetAtTime(
        Math.max(0.0001, targetGainFor(volume)),
        sharedCtx.currentTime,
        0.18,
      );
      return;
    } catch {
      // 重建节点
    }
  }
  startAmbient(kind, volume);
}

// 2026-12-07：设置页试听指定声景 2.5 秒，随后自动平滑停止。
export function previewAmbientSound(kind: AmbientSound, volume: number): void {
  clearTimeout(previewTimer);
  if (kind === 'off') {
    stopAmbientSound();
    return;
  }
  activePreview = true;
  startAmbient(kind, volume > 0 ? volume : 35);
  previewTimer = setTimeout(() => {
    activePreview = false;
    stopAmbientSound();
  }, 2500);
}

// 2026-12-07：仅供单元测试检查当前活跃白噪音状态，不对外暴露内部音频节点。
export function getActiveAmbientKind(): AmbientSound {
  return activeAmbient ? activeAmbient.kind : 'off';
}

// 2026-12-14：仅供单元测试重置共享 AudioContext 句柄，避免用例间串扰。
export function resetAudioForTests(): void {
  clearTimeout(previewTimer);
  previewTimer = undefined;
  activePreview = false;
  cancelIdleSuspend();
  chimePendingUntil = 0;
  lastExternalChimeAt = -Infinity;
  teardownAmbientNow(false);
  sharedCtx = null;
}
