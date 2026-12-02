// 2026-11-30：本地按键与授权后的跨应用信号共用动作入口，不采集或保存输入内容。
import { useEffect, useRef, useState } from 'react';
import { onEvent } from './api';
export type TypingState = 'idle' | 'tapL' | 'tapR';
export function useTypingReaction(globalEnabled: boolean, onError: (message: string) => void): TypingState {
  const [state, setState] = useState<TypingState>('idle');
  const left = useRef(false);
  const lastPulse = useRef(-Infinity);
  const reset = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => {
    let disposed = false;
    let unsubscribe = () => {};
    function pulse() {
      const now = performance.now();
      if (disposed || now - lastPulse.current < 35) return;
      lastPulse.current = now;
      left.current = !left.current;
      setState(left.current ? 'tapL' : 'tapR');
      clearTimeout(reset.current);
      reset.current = setTimeout(() => setState('idle'), 160);
    }
    function localKey(event: KeyboardEvent) {
      if (event.key === 'Escape' || ['Shift', 'Control', 'Alt', 'Meta', 'CapsLock'].includes(event.key)) return;
      pulse();
    }
    // 2026-11-30：窗口内监听无需输入监控权限，也不受跨应用开关影响。
    window.addEventListener('keydown', localKey);
    void onEvent('typing-pulse', () => {
      // 2026-11-30：窗口有焦点时以本地事件为准，避免一次按键敲两次。
      if (globalEnabled && !document.hasFocus()) pulse();
    }).then(off => { if (disposed) off(); else unsubscribe = off; }).catch(e => { if (!disposed) onError(String(e)); });
    return () => { disposed = true; window.removeEventListener('keydown', localKey); unsubscribe(); clearTimeout(reset.current); };
  }, [globalEnabled, onError]);
  return state;
}
