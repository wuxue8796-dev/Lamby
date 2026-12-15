// 2026-12-14：验证音频空闲自动 suspend() 释放 coreaudiod，以及白噪音与提示音协同不误挂起。
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { getActiveAmbientKind, playChime, playChimeDebounced, resetAudioForTests, stopAmbientSound, syncAmbientSound } from '../src/lib/sound';

class FakeAudioContext {
  state: AudioContextState = 'running';
  currentTime = 0;
  sampleRate = 44100;
  destination = {};
  suspend = vi.fn(async () => { this.state = 'suspended'; });
  resume = vi.fn(async () => { this.state = 'running'; });

  createOscillator() {
    return {
      type: 'sine',
      frequency: { setValueAtTime: vi.fn() },
      connect: vi.fn(),
      start: vi.fn(),
      stop: vi.fn(),
      disconnect: vi.fn(),
    };
  }
  createGain() {
    return {
      gain: {
        setValueAtTime: vi.fn(),
        exponentialRampToValueAtTime: vi.fn(),
        setTargetAtTime: vi.fn(),
      },
      connect: vi.fn(),
      disconnect: vi.fn(),
    };
  }
  createBiquadFilter() {
    return {
      type: 'lowpass',
      frequency: { setValueAtTime: vi.fn() },
      connect: vi.fn(),
      disconnect: vi.fn(),
    };
  }
  createBuffer(_channels: number, length: number) {
    const data = new Float32Array(length);
    return { getChannelData: () => data };
  }
  createBufferSource() {
    return {
      buffer: null,
      loop: false,
      connect: vi.fn(),
      start: vi.fn(),
      stop: vi.fn(),
      disconnect: vi.fn(),
    };
  }
}

let createdContexts: FakeAudioContext[] = [];

describe('sound.ts AudioContext 空闲自动 suspend', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    createdContexts = [];
    resetAudioForTests();
    vi.stubGlobal('AudioContext', class extends FakeAudioContext {
      constructor() {
        super();
        createdContexts.push(this);
      }
    });
  });

  afterEach(() => {
    resetAudioForTests();
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('播放提示音结束后自动 suspend，再次播放时自动 resume', () => {
    playChime('done');
    expect(createdContexts.length).toBe(1);
    const ctx = createdContexts[0];
    expect(ctx.suspend).not.toHaveBeenCalled();

    vi.advanceTimersByTime(700);
    expect(ctx.suspend).toHaveBeenCalledTimes(1);
    expect(ctx.state).toBe('suspended');

    playChime('focus');
    expect(ctx.resume).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(700);
    expect(ctx.suspend).toHaveBeenCalledTimes(2);
  });

  it('白噪音淡出停止后自动 suspend；白噪音播放期间提示音结束不误挂起', () => {
    syncAmbientSound('rain', 40, true);
    expect(getActiveAmbientKind()).toBe('rain');
    const ctx = createdContexts[0];

    // 白噪音播放期间响提示音，提示音播完后不应挂起 AudioContext。
    playChime('done');
    vi.advanceTimersByTime(700);
    expect(ctx.suspend).not.toHaveBeenCalled();

    // 停止白噪音后经 380ms 淡出完成并自动 suspend。
    syncAmbientSound('rain', 40, false);
    expect(ctx.suspend).not.toHaveBeenCalled();
    vi.advanceTimersByTime(400);
    expect(getActiveAmbientKind()).toBe('off');
    expect(ctx.suspend).toHaveBeenCalledTimes(1);

    // 再次开启白噪音会 resume 并取消挂起。
    syncAmbientSound('brown', 35, true);
    expect(ctx.resume).toHaveBeenCalledTimes(1);
    stopAmbientSound();
    vi.advanceTimersByTime(400);
    expect(ctx.suspend).toHaveBeenCalledTimes(2);
  });

  it('多 Agent 并发完成 3 秒防抖抑制重复 done 提示音，紧急 blocked 不受抑制', () => {
    expect(playChimeDebounced('done')).toBe(true);
    vi.advanceTimersByTime(500);
    expect(playChimeDebounced('done')).toBe(false);
    // blocked 审批提醒立即放行
    expect(playChimeDebounced('blocked')).toBe(true);
    // 超过 3 秒后新的 done 提示音恢复播放
    vi.advanceTimersByTime(3100);
    expect(playChimeDebounced('done')).toBe(true);
  });
});
