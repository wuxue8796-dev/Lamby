// 2026-11-30：回归验证 HTML 的窗口内打字效果，以及跨应用事件和专注形态。
import React from 'react';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import App from '../src/App';
import { previewSnapshot } from '../src/lib/preview';
import type { Snapshot } from '../src/lib/types';
const state = vi.hoisted(() => ({
  snapshot: null as Snapshot | null,
  listeners: new Map<string, (value: unknown) => void>(),
  focusAlert: vi.fn().mockResolvedValue([]),
  dismissAlert: vi.fn().mockResolvedValue([]),
  dismissAllAlerts: vi.fn().mockResolvedValue([]),
  clearHistory: vi.fn().mockResolvedValue([]),
  dispatched: vi.fn(),
}));
vi.mock('../src/lib/api', () => ({
  desktop: false, preview: false,
  getSnapshot: async () => state.snapshot,
  dispatch: async (action: unknown) => { state.dispatched(action); return state.snapshot; },
  onEvent: async (name: string, handler: (value: unknown) => void) => {
    state.listeners.set(name, handler);
    return () => { if (state.listeners.get(name) === handler) state.listeners.delete(name); };
  },
  layout: async () => {}, keyboardPermission: async () => false, backup: async () => null,
  getAutostart: async () => false, setAutostart: async (v: boolean) => v,
  getIntegrations: async () => ({
    config: { enabled: true, herdrWatch: true, customHerdrBin: '', customCodexConfig: '', customGeminiHooks: '', customClaudeSettings: '' },
    notifyScript: 'lamby-notify', herdrBin: null, herdrRunning: false,
    codexConfigPath: '~/.codex/config.toml', codexDetected: false, codexConnected: false,
    geminiHooksPath: '~/.gemini/config/hooks.json', geminiDetected: false, geminiConnected: false,
    claudeSettingsPath: '~/.claude/settings.json', claudeDetected: false, claudeConnected: false,
  }),
  getExternalAlerts: async () => [],
  getExternalAlertHistory: async () => [],
  getAgentActivity: async () => ({ workingCount: 0, workingApps: [] }),
  clearExternalAlertHistory: async () => { state.clearHistory(); return []; },
  dismissAllExternalAlerts: async () => { state.dismissAllAlerts(); return []; },
  dismissExternalAlert: async (id: string) => { state.dismissAlert(id); return []; },
  focusExternalAlert: async (id: string, tid: string) => { state.focusAlert(id, tid); return []; },
}));
beforeEach(() => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  vi.spyOn(document, 'hasFocus').mockReturnValue(false);
  state.snapshot = previewSnapshot('bongo'); state.listeners.clear();
});
afterEach(() => { cleanup(); vi.useRealTimers(); vi.unstubAllGlobals(); vi.restoreAllMocks(); });
async function mount() { await act(async () => { render(<App />); }); }
function frame() { return screen.getByRole('img', { name: '敲键盘小羊' }).getAttribute('src'); }
it('跨应用开关关闭时，窗口内打字仍左右交替并在停下后归位', async () => {
  await mount();
  fireEvent.keyDown(window, { key: 'a', code: 'KeyA' }); expect(frame()).toBe('/pets/lamby_tapL.png');
  act(() => vi.advanceTimersByTime(50));
  fireEvent.keyDown(window, { key: 'b', code: 'KeyB' }); expect(frame()).toBe('/pets/lamby_tapR.png');
  act(() => vi.advanceTimersByTime(160)); expect(frame()).toBe('/pets/lamby_idle.png');
});
it('在待办输入框中输入，也会驱动小羊敲键盘', async () => {
  await mount(); fireEvent.click(screen.getByRole('button', { name: '小羊：展开或收起待办' }));
  fireEvent.keyDown(screen.getByLabelText('快速新增任务'), { key: 'a', code: 'KeyA' });
  expect(frame()).toBe('/pets/lamby_tapL.png');
});
it('开启跨应用联动后，原生敲击事件驱动动画', async () => {
  state.snapshot!.settings.keyboardReaction = true; await mount();
  act(() => state.listeners.get('typing-pulse')?.(null));
  expect(frame()).toBe('/pets/lamby_tapL.png');
});
it('跨应用开关关闭时，不响应原生敲击事件', async () => {
  await mount(); act(() => state.listeners.get('typing-pulse')?.(null));
  expect(frame()).toBe('/pets/lamby_idle.png');
});
it('窗口有焦点时，不把同一次本地和原生按键算成两次', async () => {
  state.snapshot!.settings.keyboardReaction = true;
  vi.mocked(document.hasFocus).mockReturnValue(true); await mount();
  act(() => state.listeners.get('typing-pulse')?.(null));
  expect(frame()).toBe('/pets/lamby_idle.png');
  fireEvent.keyDown(window, { key: 'a', code: 'KeyA' });
  expect(frame()).toBe('/pets/lamby_tapL.png');
});
it('专注形态中的小羊同样响应打字', async () => {
  state.snapshot!.focus = { id: 'focus', taskId: 'preview-1', title: '正在专注', kind: 'focus', phase: 'running', plannedSeconds: 1500, elapsedSeconds: 10, interrupted: false, recorded: false };
  await mount(); fireEvent.keyDown(window, { key: 'a', code: 'KeyA' });
  expect(frame()).toBe('/pets/lamby_tapL.png');
  expect(screen.getByLabelText('剩余时间').textContent).toBe('约 25m');
});
// 2026-12-01：喝水提醒待确认时不能锁死静态端水杯姿势，打字仍应触发敲键盘，停手后恢复端水杯。
it('喝水提醒待确认时打字仍驱动敲键盘，停手后恢复端水杯', async () => {
  state.snapshot!.hydration.pending = true;
  state.snapshot!.settings.keyboardReaction = true;
  await mount();
  expect(frame()).toBe('/pets/lamby_cup.png');
  act(() => state.listeners.get('typing-pulse')?.(null));
  expect(frame()).toBe('/pets/lamby_tapL.png');
  act(() => vi.advanceTimersByTime(160));
  expect(frame()).toBe('/pets/lamby_cup.png');
});
// 2026-12-01：外部任务提醒气泡支持跳转分屏与消除，且不阻塞打字敲击。
it('外部任务提醒气泡展示来源与跳转按钮，且不影响打字动画', async () => {
  state.snapshot!.settings.keyboardReaction = true;
  await mount();
  act(() => state.listeners.get('external-alerts')?.([
    { id: 'a1', source: 'herdr', status: 'done', title: 'Codex 任务已完成', body: 'Lamby · build', context: 'Lamby · t1', terminalId: 't1', createdAt: '2026-12-01T14:00:00+08:00' },
  ]));
  expect(screen.getByText('Herdr')).toBeTruthy();
  expect(screen.getByText('Codex 任务已完成')).toBeTruthy();
  expect(screen.getByText('Lamby · build')).toBeTruthy();
  expect(screen.getByText(/Lamby · t1/)).toBeTruthy();
  act(() => vi.advanceTimersByTime(520));
  act(() => state.listeners.get('typing-pulse')?.(null));
  expect(frame()).toBe('/pets/lamby_tapL.png');
  await act(async () => { fireEvent.click(screen.getByRole('button', { name: '去看看' })); });
  expect(state.focusAlert).toHaveBeenCalledWith('a1', 't1');
});
// 2026-12-01：外部提醒去除重复来源前缀并展示上下文、时间与三颗小泡泡连线；喝水气泡同样带连线。
// 2026-12-02：使用本地时间构造 ISO 字符串，保证在 UTC（GitHub Actions）与任意本地时区下均稳定展示为 14:05。
it('外部提醒气泡去重来源前缀并展示上下文与小泡泡连线', async () => {
  const { container } = render(<App />);
  await act(async () => {});
  const localAlertTime = new Date(2026, 11, 1, 14, 5, 0).toISOString();
  act(() => state.listeners.get('external-alerts')?.([
    { id: 'g1', source: 'gemini', status: 'done', title: 'Gemini 任务已完成', body: '已修复权限与连线样式', context: 'Lamby · t6', terminalId: 't6', createdAt: localAlertTime },
  ]));
  expect(screen.getByText('Gemini')).toBeTruthy();
  expect(screen.getByText('任务已完成')).toBeTruthy();
  expect(screen.queryByText('Gemini 任务已完成')).toBeNull();
  expect(screen.getByText('Lamby · t6 · 14:05')).toBeTruthy();
  expect(container.querySelectorAll('.bubble-trail i').length).toBe(3);

  state.snapshot!.hydration.pending = true;
  await act(async () => { state.listeners.get('snapshot')?.({ ...state.snapshot! }); });
  expect(screen.getByText('喝口水吧')).toBeTruthy();
  expect(container.querySelectorAll('.bubble-trail i').length).toBe(3);
});
// 2026-12-01：专注结束 10 秒倒数预告气泡优先展示，并支持延后 5 分钟、立即锁屏与跳过。
it('专注结束预告气泡展示倒数并派发延后、立即触发与跳过动作', async () => {
  state.dispatched.mockClear();
  state.snapshot!.focusEndPrompt = { mode: 'lock_screen', remainingSeconds: 8, taskTitle: '写接口文档' };
  await mount();
  expect(screen.getByText('8 秒后强制锁屏')).toBeTruthy();
  expect(screen.getByText('写接口文档')).toBeTruthy();
  await act(async () => { fireEvent.click(screen.getByRole('button', { name: '延后 5 分钟' })); });
  expect(state.dispatched).toHaveBeenCalledWith({ op: 'extend_focus', minutes: 5 });
  await act(async () => { fireEvent.click(screen.getByRole('button', { name: '立即锁屏' })); });
  expect(state.dispatched).toHaveBeenCalledWith({ op: 'trigger_focus_end_now' });
  await act(async () => { fireEvent.click(screen.getByRole('button', { name: '跳过' })); });
  expect(state.dispatched).toHaveBeenCalledWith({ op: 'dismiss_focus_end_prompt' });
});
// 2026-12-01：专注卡可见且专注完成时，倒计时融合在专注卡内部，不再叠放上方独立预告气泡。
it('专注卡展示完成状态时，卡内融合倒计时且不重复渲染上方预告气泡', async () => {
  state.snapshot!.focus = { id: 'focus', taskId: 'preview-1', title: '测试专注', kind: 'focus', phase: 'finished', plannedSeconds: 60, elapsedSeconds: 60, interrupted: false, recorded: true, endAction: 'overlay' };
  state.snapshot!.focusEndPrompt = { mode: 'overlay', remainingSeconds: 3, taskTitle: '测试专注' };
  const { container } = render(<App />);
  await act(async () => {});
  expect(container.querySelector('.focus-end-bubble')).toBeNull();
  expect(container.querySelector('.fc-countdown-box')).toBeTruthy();
  expect(screen.getByText('专注完成啦 · 准备休息')).toBeTruthy();
});
// 2026-12-03：紧急 blocked 审批气泡优先穿透喝水提醒；多条提醒支持翻页与全部已读，且可在面板查看历史记录。
it('AI 紧急 blocked 气泡穿透喝水提醒，多条提醒支持翻页与全部已读', async () => {
  state.snapshot!.hydration.pending = true;
  state.dismissAllAlerts.mockClear();
  await mount();
  expect(screen.getByText('喝口水吧')).toBeTruthy();
  const t = new Date(2026, 11, 3, 10, 0, 0).toISOString();
  act(() => state.listeners.get('external-alerts')?.([
    { id: 'c1', source: 'claude', status: 'blocked', title: 'Claude 等待你的确认', body: '允许执行测试命令？', context: 'Lamby', terminalId: null, createdAt: t },
    { id: 'c2', source: 'codex', status: 'done', title: 'Codex 任务已完成', body: '已生成变更', context: 'Lamby', terminalId: null, createdAt: t },
  ]));
  expect(screen.getByText('等待你的确认')).toBeTruthy();
  expect(screen.getByText('1/2')).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: '全部已读' }));
  expect(state.dismissAllAlerts).toHaveBeenCalled();

  // 关闭喝水后，验证多条提醒上下翻页
  state.snapshot!.hydration.pending = false;
  await act(async () => { state.listeners.get('snapshot')?.({ ...state.snapshot! }); });
  act(() => state.listeners.get('external-alerts')?.([
    { id: 'd1', source: 'codex', status: 'done', title: 'Codex 任务一', body: '正文一', context: 'Lamby', terminalId: null, createdAt: t },
    { id: 'd2', source: 'gemini', status: 'done', title: 'Gemini 任务二', body: '正文二', context: 'Lamby', terminalId: null, createdAt: t },
  ]));
  expect(screen.getByText('任务一')).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: '下一条提醒' }));
  expect(screen.getByText('任务二')).toBeTruthy();
  expect(screen.getByText('2/2')).toBeTruthy();
});
it('会议免打扰模式隐藏喝水气泡，且头部按钮可一键切换', async () => {
  state.dispatched.mockClear();
  state.snapshot!.hydration.pending = true;
  state.snapshot!.dndActive = true;
  state.snapshot!.settings.dndMode = '1h';
  await mount();
  expect(screen.queryByText('喝口水吧')).toBeNull();
  expect(screen.getByLabelText('免打扰中')).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: '小羊：展开或收起待办' }));
  await act(async () => { fireEvent.click(screen.getByRole('button', { name: '关闭免打扰' })); });
  expect(state.dispatched).toHaveBeenCalledWith({ op: 'set_dnd', mode: 'off' });
});
// 2026-12-03：小羊 Agent 三态专属微状态（working 绿呼吸点与计数、blocked 暖黄感叹号、done 举蹄欢呼帧+撒花）及瞌睡动作帧。
it('小羊按 Agent 状态呈现绿呼吸点、暖黄感叹号与完成举蹄撒花微动效', async () => {
  const { container } = render(<App />);
  await act(async () => {});
  act(() => state.listeners.get('agent-activity')?.({ workingCount: 2, workingApps: ['Claude', 'Codex'] }));
  expect(container.querySelector('.pet-working-badge')).toBeTruthy();
  expect(screen.getByLabelText('2 个 Agent 运行中：Claude · Codex')).toBeTruthy();
  expect(container.querySelector('.pet-working-num')?.textContent).toBe('2');

  const t = new Date(2026, 11, 3, 11, 30, 0).toISOString();
  act(() => state.listeners.get('external-alerts')?.([
    { id: 'b1', source: 'claude', status: 'blocked', title: 'Claude 等待你的确认', body: '确认执行？', context: 'Lamby', terminalId: null, createdAt: t },
  ]));
  expect(container.querySelector('.pet-blocked-exclaim')?.textContent).toBe('!');
  expect(container.querySelector('.pet-working-badge')).toBeNull();

  act(() => state.listeners.get('external-alerts')?.([
    { id: 'd9', source: 'codex', status: 'done', title: 'Codex 任务已完成', body: '全部测试通过', context: 'Lamby', terminalId: null, createdAt: t },
  ]));
  expect(frame()).toBe('/pets/lamby_celebrate.png');
  expect(container.querySelectorAll('.pet-confetti i').length).toBe(6);
  act(() => vi.advanceTimersByTime(1200));
  expect(container.querySelector('.pet-confetti')).toBeNull();
  expect(frame()).toBe('/pets/lamby_idle.png');
});
it('免打扰默认保持清醒待机仅挂月亮，连续 3 分钟无交互才自然打瞌睡并飘浮 zZz，按键立即唤醒', async () => {
  state.snapshot!.dndActive = true;
  state.snapshot!.settings.dndMode = '1h';
  const { container } = render(<App />);
  await act(async () => {});
  // 免打扰默认仍为清醒待机态，只挂专属月亮 🌙
  expect(frame()).toBe('/pets/lamby_idle.png');
  expect(screen.getByLabelText('免打扰中')).toBeTruthy();
  expect(container.querySelector('.pet-sleepy-zzz')).toBeNull();
  fireEvent.keyDown(window, { key: 'a', code: 'KeyA' });
  expect(frame()).toBe('/pets/lamby_tapL.png');
  act(() => vi.advanceTimersByTime(160));
  expect(frame()).toBe('/pets/lamby_idle.png');

  // 关闭免打扰后，满 3 分钟无操作才自然进入鼻涕泡瞌睡帧，右上角飘 zZz（不挂月亮），按键立即醒来
  state.snapshot!.dndActive = false;
  state.snapshot!.settings.dndMode = 'off';
  await act(async () => { state.listeners.get('snapshot')?.({ ...state.snapshot! }); });
  expect(frame()).toBe('/pets/lamby_idle.png');
  act(() => vi.advanceTimersByTime(180_000));
  expect(frame()).toBe('/pets/lamby_sleepy.png');
  expect(container.querySelector('.pet-sleepy-zzz')).toBeTruthy();
  expect(screen.queryByLabelText('免打扰中')).toBeNull();
  fireEvent.keyDown(window, { key: 'k', code: 'KeyK' });
  expect(frame()).toBe('/pets/lamby_tapR.png');
  expect(container.querySelector('.pet-sleepy-zzz')).toBeNull();
  act(() => vi.advanceTimersByTime(160));
  expect(frame()).toBe('/pets/lamby_idle.png');
});
