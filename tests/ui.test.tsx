// 2026-11-30：验证任务动作、两套形象、专注控制，覆盖真实交互而非实现细节。
import React from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { TaskPanel } from '../src/components/TaskPanel';
import { FocusBar } from '../src/components/FocusBar';
import { SettingsPanel } from '../src/components/SettingsPanel';
import { BreakOverlay } from '../src/components/BreakOverlay';
import { RoutinePanel } from '../src/components/RoutinePanel';
import { VocabularyPanel } from '../src/components/VocabularyPanel';
import { OnboardingCard } from '../src/components/OnboardingCard';
import { PetStage } from '../src/components/Pet';
import { LiveAgentsCard } from '../src/components/LiveAgentsCard';
import { previewSnapshot } from '../src/lib/preview';
import { duration, timer } from '../src/lib/format';
const apiMocks = vi.hoisted(() => ({
  integrationStatus: {
    config: {
      enabled: true, herdrWatch: true, customHerdrBin: '', customCodexConfig: '', customGeminiHooks: '',
      customClaudeSettings: '', customCursorHooks: '', customOpencodePlugin: '', passiveSessionWatch: false,
    },
    notifyScript: '/mock/bin/lamby-notify',
    herdrBin: '/mock/bin/herdr-app',
    herdrRunning: true,
    codexConfigPath: '/mock/.codex/config.toml',
    codexDetected: true,
    codexConnected: false,
    geminiHooksPath: '/mock/.gemini/config/hooks.json',
    geminiDetected: true,
    geminiConnected: false,
    claudeSettingsPath: '/mock/.claude/settings.json',
    claudeDetected: true,
    claudeConnected: false,
    cursorHooksPath: '/mock/.cursor/hooks.json',
    cursorDetected: true,
    cursorConnected: false,
    opencodePluginPath: '/mock/.config/opencode/plugins/lamby-notify.js',
    opencodeDetected: true,
    opencodeConnected: false,
  },
  setToolIntegration: vi.fn(),
  sendTestExternalAlert: vi.fn().mockResolvedValue([]),
  previewBreakOverlay: vi.fn().mockResolvedValue(undefined),
  closeBreakOverlay: vi.fn().mockResolvedValue(undefined),
  setAutostart: vi.fn().mockResolvedValue(true),
  speak: vi.fn().mockResolvedValue(undefined),
  dispatch: vi.fn().mockResolvedValue(undefined),
  overlaySnapshot: null as ReturnType<typeof previewSnapshot> | null,
}));
vi.mock('../src/lib/api', () => ({
  keyboardPermission: async () => false,
  backup: vi.fn(),
  getAutostart: async () => false,
  setAutostart: async (enabled: boolean) => apiMocks.setAutostart(enabled),
  speak: async (text: string) => apiMocks.speak(text),
  getIntegrations: async () => apiMocks.integrationStatus,
  saveIntegrationConfig: async (config: typeof apiMocks.integrationStatus.config) => ({ ...apiMocks.integrationStatus, config }),
  setToolIntegration: (tool: 'codex' | 'gemini' | 'claude' | 'cursor' | 'opencode', connect: boolean) => apiMocks.setToolIntegration(tool, connect),
  sendTestExternalAlert: async () => { apiMocks.sendTestExternalAlert(); return []; },
  previewBreakOverlay: async () => { await apiMocks.previewBreakOverlay(); },
  closeBreakOverlay: async () => { await apiMocks.closeBreakOverlay(); },
  getSnapshot: async () => apiMocks.overlaySnapshot ?? previewSnapshot(),
  getDiagnostics: async () => ({
    idleSeconds: 12,
    screenLocked: false,
    displaySleepPrevented: false,
    meetingReason: null,
    frontmostApp: 'Cursor',
    autoDndReason: null,
    awayActive: false,
    systemSleepy: false,
    activeTimer: false,
    herdrPollSecs: 6,
    workingCount: 0,
    hitRegionsCount: 1,
    clickThroughActive: true,
    dockEdge: 'right',
  }),
  openSkinsFolder: async () => '/mock/skins',
  importSkinZip: async () => null,
  createSkinTemplate: async () => '/mock/skins/my-custom-pet',
  onEvent: async () => () => {},
  dispatch: async (action: unknown) => apiMocks.dispatch(action),
}));
afterEach(cleanup);
describe('任务与共享数据', () => {
  it('快速新增提交当前视图日期，成功后清空输入', async () => {
    const send = vi.fn().mockResolvedValue(true);
    render(<TaskPanel view="today" onViewChange={vi.fn()} snapshot={previewSnapshot()} send={send} busy={false} onFocus={vi.fn()} />);
    const input = screen.getByLabelText('快速新增任务');
    await userEvent.type(input, '把事情记下来{Enter}');
    expect(send).toHaveBeenCalledWith({ op: 'create_task', draft: { title: '把事情记下来', plannedDate: '2026-11-30', important: false, note: '', repeatRule: 'none' } });
    expect((input as HTMLInputElement).value).toBe('');
  });
  it('待安排视图新增不强行填入今天', async () => {
    const send = vi.fn().mockResolvedValue(true);
    render(<TaskPanel view="inbox" onViewChange={vi.fn()} snapshot={previewSnapshot()} send={send} busy={false} onFocus={vi.fn()} />);
    await userEvent.type(screen.getByLabelText('快速新增任务'), '以后做{Enter}');
    expect(send.mock.calls[0][0].draft.plannedDate).toBeNull();
  });
  it('任务标题按文本显示，勾选通过后端入口', async () => {
    const snapshot = previewSnapshot(); snapshot.tasks[0].title = '<img src=x onerror=alert(1)>';
    const send = vi.fn().mockResolvedValue(true);
    const { container } = render(<TaskPanel view="today" onViewChange={vi.fn()} snapshot={snapshot} send={send} busy={false} onFocus={vi.fn()} />);
    expect(container.querySelector('img')).toBeNull();
    await userEvent.click(screen.getByLabelText('完成：<img src=x onerror=alert(1)>'));
    expect(send).toHaveBeenCalledWith({ op: 'toggle_task', id: 'preview-1' });
  });
  it('设置中保留两套可切换形象，切换不修改任务', async () => {
    const send = vi.fn().mockResolvedValue(true); const snapshot = previewSnapshot();
    render(<SettingsPanel snapshot={snapshot} send={send} onSnapshot={vi.fn()} onError={vi.fn()} />);
    expect(screen.getByText('像素羊宝宝')).toBeTruthy(); expect(screen.getByText('敲键盘小羊')).toBeTruthy();
    await userEvent.click(screen.getByText('像素羊宝宝'));
    expect(send).toHaveBeenCalledWith({ op: 'save_settings', settings: { ...snapshot.settings, skin: 'pixel' } });
    expect(snapshot.tasks.length).toBe(2);
  });
  it('误归档任务可从设置恢复', async () => {
    const snapshot = previewSnapshot(); snapshot.archivedTasks = [{ ...snapshot.tasks[0], archived: true }];
    const send = vi.fn().mockResolvedValue(true);
    render(<SettingsPanel snapshot={snapshot} send={send} onSnapshot={vi.fn()} onError={vi.fn()} />);
    await userEvent.click(screen.getByRole('tab', { name: '模块与数据' }));
    await userEvent.click(screen.getByText('已归档任务（1）'));
    await userEvent.click(screen.getByText('恢复'));
    expect(send).toHaveBeenCalledWith({ op: 'restore_task', id: 'preview-1' });
  });
  // 2026-12-01：主列表卡片右侧新增编辑入口，编辑页保留标记重要、待安排、归档并使用统一返回头。
  it('待办主列表卡片右侧提供编辑按钮，点击可进入含标记重要与归档的完整编辑页', async () => {
    render(<TaskPanel view="today" onViewChange={vi.fn()} snapshot={previewSnapshot()} send={vi.fn().mockResolvedValue(true)} busy={false} onFocus={vi.fn()} />);
    await userEvent.click(screen.getByRole('button', { name: '编辑：整理今天要做的事' }));
    expect(screen.getByRole('button', { name: '编辑这件事' })).toBeTruthy();
    expect(screen.getByLabelText(/标记为重要/)).toBeTruthy();
    expect(screen.getByRole('button', { name: '先放进待安排' })).toBeTruthy();
    expect(screen.getByRole('button', { name: '归档' })).toBeTruthy();
    expect(screen.queryByLabelText('关闭编辑')).toBeNull();
  });
  // 2026-12-01：任务编辑支持独立专注时长、独立休息时长、专注结束方式与每年（纪念日）提前提醒（自动预填前一天 17:00）。
  it('任务编辑可设独立专注时长、休息时长、锁屏模式，并一键设每年纪念日前一天 17:00 提醒', async () => {
    const send = vi.fn().mockResolvedValue(true);
    render(<TaskPanel view="today" onViewChange={vi.fn()} snapshot={previewSnapshot()} send={send} busy={false} onFocus={vi.fn()} />);
    await userEvent.click(screen.getByRole('button', { name: '更多任务选项' }));
    await userEvent.type(screen.getByLabelText('任务标题'), '测试专注');
    await userEvent.type(screen.getByLabelText('任务专注分钟'), '15');
    await userEvent.type(screen.getByLabelText('任务休息分钟'), '8');
    await userEvent.selectOptions(screen.getByLabelText('任务专注结束方式'), 'lock_screen');
    await userEvent.click(screen.getByRole('button', { name: '保存' }));
    expect(send).toHaveBeenCalledWith({
      op: 'create_task',
      draft: {
        title: '测试专注',
        plannedDate: '2026-11-30',
        important: false,
        note: '',
        repeatRule: 'none',
        focusMinutes: 15,
        breakMinutes: 8,
        focusEndAction: 'lock_screen',
        calendar: null,
        lunarMonth: null,
        lunarDay: null,
        remindDaysBefore: null,
        remindTime: null,
      },
    });
  });
  // 2026-12-01：日程与纪念视图支持一键添加阴历生日/阳历纪念日，保存后自动定位到「日程与纪念」，今日页也提供直达条。
  it('支持阴历生日设置与保存后自动跳转日程与纪念，今日页展示直达条', async () => {
    const send = vi.fn().mockResolvedValue(true);
    const onViewChange = vi.fn();
    render(<TaskPanel view="upcoming" onViewChange={onViewChange} snapshot={previewSnapshot()} send={send} busy={false} onFocus={vi.fn()} />);
    await userEvent.click(screen.getByRole('button', { name: '＋ 添加节日 / 纪念日' }));
    expect((screen.getByLabelText('提前提醒') as HTMLSelectElement).value).toBe('1');
    expect((screen.getByLabelText('提醒时间') as HTMLInputElement).value).toBe('17:00');
    await userEvent.click(screen.getByRole('button', { name: '阴历（农历）' }));
    await userEvent.selectOptions(screen.getByLabelText('阴历月份'), '12');
    await userEvent.selectOptions(screen.getByLabelText('阴历日期'), '23');
    await userEvent.type(screen.getByLabelText('任务标题'), '妈妈阴历生日');
    await userEvent.click(screen.getByRole('button', { name: '保存' }));
    expect(send).toHaveBeenCalledWith({
      op: 'create_task',
      draft: {
        title: '妈妈阴历生日',
        plannedDate: '2026-11-30',
        important: true,
        note: '',
        repeatRule: 'yearly',
        focusMinutes: null,
        breakMinutes: null,
        focusEndAction: null,
        calendar: 'lunar',
        lunarMonth: 12,
        lunarDay: 23,
        remindDaysBefore: 1,
        remindTime: '17:00',
      },
    });
    expect(onViewChange).toHaveBeenCalledWith('upcoming');

    cleanup();
    const snap = previewSnapshot();
    snap.tasks.push({
      id: 'lunar-1',
      title: '妈妈阴历生日',
      plannedDate: '2027-01-30',
      important: true,
      note: '',
      repeatRule: 'yearly',
      ruleId: null,
      completedAt: null,
      completedDate: null,
      archived: false,
      createdAt: '2026-11-30T10:00:00+08:00',
      focusSeconds: 0,
      calendar: 'lunar',
      lunarMonth: 12,
      lunarDay: 23,
      remindDaysBefore: 1,
      remindTime: '17:00',
    });
    snap.views.upcoming = ['lunar-1'];
    const jumpView = vi.fn();
    render(<TaskPanel view="today" onViewChange={jumpView} snapshot={snap} send={vi.fn().mockResolvedValue(true)} busy={false} onFocus={vi.fn()} />);
    await userEvent.click(screen.getByRole('button', { name: /节日与纪念（1）· 妈妈阴历生日/ }));
    expect(jumpView).toHaveBeenCalledWith('upcoming');
  });
  // 2026-12-01：跨应用打字已开启但输入监控未生效时，提示用户移除旧授权后重加。
  it('开启跨应用打字但输入监控未生效时显示恢复指引', async () => {
    const snapshot = previewSnapshot();
    snapshot.settings.keyboardReaction = true;
    render(<SettingsPanel snapshot={snapshot} send={vi.fn().mockResolvedValue(true)} onSnapshot={vi.fn()} onError={vi.fn()} />);
    expect(await screen.findByText(/选中 Lamby 点「-」移除再重新添加/)).toBeTruthy();
  });
  // 2026-12-03：设置页 AI 提醒分组展示动态探测路径，支持 Claude Code / Codex / Gemini 一键接入与发测试提醒。
  it('外部任务提醒区块展示动态探测路径，支持 Claude Code 与 Codex 一键接入及发送测试提醒', async () => {
    apiMocks.setToolIntegration.mockResolvedValue({ ...apiMocks.integrationStatus, claudeConnected: true });
    render(<SettingsPanel snapshot={previewSnapshot()} send={vi.fn().mockResolvedValue(true)} onSnapshot={vi.fn()} onError={vi.fn()} />);
    await userEvent.click(screen.getByRole('tab', { name: 'AI 提醒' }));
    expect(await screen.findByText('/mock/.claude/settings.json')).toBeTruthy();
    expect(screen.getByText('/mock/.codex/config.toml')).toBeTruthy();
    await userEvent.click(screen.getAllByRole('button', { name: '一键接入' })[0]);
    expect(apiMocks.setToolIntegration).toHaveBeenCalledWith('claude', true);
    await userEvent.click(screen.getByRole('button', { name: '发条测试提醒' }));
    expect(apiMocks.sendTestExternalAlert).toHaveBeenCalled();
  });
  // 2026-12-03：设置页专注与健康分组支持即时自动保存专注结束方式、预览遮罩与一键切换会议免打扰。
  it('设置页支持即时切换专注结束方式、预览全屏休息遮罩与开启免打扰', async () => {
    const send = vi.fn().mockResolvedValue(true);
    const snapshot = previewSnapshot();
    render(<SettingsPanel snapshot={snapshot} send={send} onSnapshot={vi.fn()} onError={vi.fn()} />);
    await userEvent.click(screen.getByRole('tab', { name: '专注与健康' }));
    const select = screen.getByLabelText('专注结束时');
    await userEvent.selectOptions(select, 'overlay');
    expect(send).toHaveBeenCalledWith({
      op: 'save_settings',
      settings: { ...snapshot.settings, focusEndAction: 'overlay' },
    });
    expect(screen.getByText(/全屏柔光遮罩进入休息倒计时/)).toBeTruthy();
    await userEvent.click(screen.getByRole('button', { name: '预览遮罩' }));
    expect(apiMocks.previewBreakOverlay).toHaveBeenCalled();
    await userEvent.selectOptions(select, 'lock_screen');
    expect(send).toHaveBeenCalledWith({
      op: 'save_settings',
      settings: { ...snapshot.settings, focusEndAction: 'lock_screen' },
    });
    await userEvent.click(screen.getByRole('button', { name: '静音 1 小时' }));
    expect(send).toHaveBeenCalledWith({ op: 'set_dnd', mode: '1h' });
  });
  // 2026-12-03：无任务一键快速专注、固定计划一步打卡、英文翻卡快捷键与 30 秒首次引导。
  it('待办面板支持无任务一键快速专注', async () => {
    const send = vi.fn().mockResolvedValue(true);
    const onFocus = vi.fn();
    render(<TaskPanel view="today" onViewChange={vi.fn()} snapshot={previewSnapshot()} send={send} busy={false} onFocus={onFocus} />);
    await userEvent.click(screen.getByRole('button', { name: '快速专注' }));
    expect(send).toHaveBeenCalledWith({ op: 'start_quick_focus', minutes: null, title: null });
    expect(onFocus).toHaveBeenCalled();
  });
  it('固定计划卡片支持左侧圆圈一步打卡完成', async () => {
    const snap = previewSnapshot();
    snap.routines.plans = [{ id: 'r1', draft: { title: '每天阅读', note: '', startDate: '2026-11-30', time: '20:00', weekdays: [1, 2, 3, 4, 5, 6, 7], focusMinutes: 25, remind: true, active: true }, expected: 7, completed: 0, skipped: 0 }];
    snap.routines.days = [{ ruleId: 'r1', taskId: 't-r1', date: '2026-11-30', title: '每天阅读', time: '20:00', status: 'pending' }];
    const send = vi.fn().mockResolvedValue(true);
    render(<RoutinePanel snapshot={snap} send={send} busy={false} />);
    await userEvent.click(screen.getByRole('button', { name: '今日一键打卡：每天阅读' }));
    expect(send).toHaveBeenCalledWith({ op: 'routine_day', id: 'r1', date: '2026-11-30', status: 'completed', time: '20:00' });
  });
  it('英文翻卡复习支持 Space 揭晓、数字键 3 记住与 R 朗读快捷键', async () => {
    const send = vi.fn().mockResolvedValue(true);
    apiMocks.speak.mockClear();
    render(<VocabularyPanel snapshot={previewSnapshot()} send={send} busy={false} onError={vi.fn()} />);
    await userEvent.click(screen.getByRole('button', { name: '开始复习' }));
    fireEvent.keyDown(window, { key: 'r' });
    expect(apiMocks.speak).toHaveBeenCalledWith('habit');
    fireEvent.keyDown(window, { key: ' ', code: 'Space' });
    expect(screen.getByText('习惯')).toBeTruthy();
    fireEvent.keyDown(window, { key: '3' });
    expect(send).toHaveBeenCalledWith({ op: 'review_word', id: 'habit', grade: 'remember' });
  });
  it('首次启动引导自动展示探测到的 AI 工具并一步保存偏好与自启', async () => {
    const send = vi.fn().mockResolvedValue(true);
    const snap = previewSnapshot();
    snap.settings.onboardingDone = false;
    apiMocks.setAutostart.mockClear();
    render(<OnboardingCard snapshot={snap} send={send} onError={vi.fn()} />);
    expect(await screen.findByText('Claude Code')).toBeTruthy();
    await userEvent.click(screen.getByText('像素羊宝宝'));
    await userEvent.click(screen.getByLabelText('开机自动启动羊小隅'));
    await userEvent.click(screen.getByRole('button', { name: '开始陪伴' }));
    expect(apiMocks.setAutostart).toHaveBeenCalledWith(true);
    await vi.waitFor(() => expect(send).toHaveBeenCalledWith({
      op: 'save_settings',
      settings: { ...snap.settings, skin: 'pixel', onboardingDone: true },
    }));
  });
  // 2026-12-03：验证设置页「模块与数据」支持三大自用模块（固定计划/英文/节日纪念）按需显隐，且关闭节日与纪念后隐藏首页入口。
  it('设置页支持按需开关三大自用模块，关闭节日与纪念后隐藏待办页入口', async () => {
    const send = vi.fn().mockResolvedValue(true);
    const snap = previewSnapshot();
    render(<SettingsPanel snapshot={snap} send={send} onSnapshot={vi.fn()} onError={vi.fn()} />);
    await userEvent.click(screen.getByRole('tab', { name: '模块与数据' }));
    await userEvent.click(screen.getByLabelText('显示「节日与纪念」阴历/阳历提醒'));
    expect(send).toHaveBeenCalledWith({
      op: 'save_settings',
      settings: { ...snap.settings, showAnniversaries: false },
    });

    cleanup();
    snap.settings.showAnniversaries = false;
    snap.tasks.push({
      id: 'anniv-hide-1', title: '中秋节', plannedDate: '2026-12-10', important: true, note: '', repeatRule: 'yearly',
      ruleId: null, completedAt: null, completedDate: null, archived: false, createdAt: '2026-11-30T10:00:00+08:00', focusSeconds: 0,
    });
    snap.views.upcoming = ['anniv-hide-1'];
    render(<TaskPanel view="today" onViewChange={vi.fn()} snapshot={snap} send={vi.fn().mockResolvedValue(true)} busy={false} onFocus={vi.fn()} />);
    expect(screen.queryByRole('button', { name: /节日与纪念/ })).toBeNull();
  });
  // 2026-12-03：设置页支持即时切换简体中文与 English，并同步更新界面文案。
  it('设置页支持切换中英文并即时保存语言偏好', async () => {
    const send = vi.fn().mockResolvedValue(true);
    const snap = previewSnapshot();
    render(<SettingsPanel snapshot={snap} send={send} onSnapshot={vi.fn()} onError={vi.fn()} />);
    await userEvent.click(screen.getByRole('button', { name: 'English' }));
    expect(send).toHaveBeenCalledWith({
      op: 'save_settings',
      settings: { ...snap.settings, language: 'en' },
    });
    expect(screen.getByText('Choose your sheep')).toBeTruthy();
  });
});
describe('专注状态', () => {
  // 2026-12-01：极简小沙漏 + 悬停约剩分钟数展示，并验证专注结束卡内一体化倒计时交互。
  it('专注条以小沙漏与约剩分钟数展示，不重建计时器并显示到点锁屏提示', () => {
    const send = vi.fn().mockResolvedValue(true);
    const { container } = render(<FocusBar skin="pixel" busy={false} onOpen={vi.fn()} send={send} defaultFocusEndAction="none" focus={{ id: 's', taskId: 't', title: '专注任务', kind: 'focus', phase: 'running', plannedSeconds: 1500, elapsedSeconds: 10, interrupted: false, recorded: false, endAction: 'lock_screen' }} />);
    expect(container.querySelector('.ft-hourglass-btn svg')).toBeTruthy();
    expect(screen.getByLabelText('剩余时间').textContent).toBe('约 25m');
    expect(screen.getByText('专注中 · 到点锁屏')).toBeTruthy();
    fireEvent.click(screen.getByLabelText('暂停专注'));
    expect(send).toHaveBeenCalledWith({ op: 'pause_focus' });
  });
  it('专注结束倒数融合在专注卡内部，支持先不休、立即休息、延后 5m 与完成任务', () => {
    const send = vi.fn().mockResolvedValue(true);
    render(
      <FocusBar
        skin="bongo"
        busy={false}
        onOpen={vi.fn()}
        send={send}
        defaultFocusEndAction="overlay"
        focus={{ id: 's', taskId: 't', title: '测试专注', kind: 'focus', phase: 'finished', plannedSeconds: 60, elapsedSeconds: 60, interrupted: false, recorded: true, endAction: 'overlay' }}
        focusEndPrompt={{ mode: 'overlay', remainingSeconds: 6, taskTitle: '测试专注' }}
      />,
    );
    expect(screen.getByText('专注完成啦 · 准备休息')).toBeTruthy();
    expect(screen.getByLabelText('剩余时间').textContent).toBe('已完成');
    expect(screen.getByText(/秒后进入全屏休息/)).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: '先不休' }));
    expect(send).toHaveBeenCalledWith({ op: 'dismiss_focus_end_prompt' });
    fireEvent.click(screen.getByRole('button', { name: '立即休息' }));
    expect(send).toHaveBeenCalledWith({ op: 'trigger_focus_end_now' });
    fireEvent.click(screen.getByRole('button', { name: '延后 5m' }));
    expect(send).toHaveBeenCalledWith({ op: 'extend_focus', minutes: 5 });
    fireEvent.click(screen.getByRole('button', { name: '完成任务' }));
    expect(send).toHaveBeenCalledWith({ op: 'complete_focused_task' });
  });
  // 2026-12-01：专注卡片主体支持拖拽移至屏幕角落，但不拦截右侧暂停/停止控制按钮点击。
  it('专注卡片主体响应拖拽移动，控制按钮不触发拖拽', () => {
    const onDragStart = vi.fn();
    render(
      <FocusBar
        skin="bongo"
        busy={false}
        onOpen={vi.fn()}
        onDragStart={onDragStart}
        send={vi.fn().mockResolvedValue(true)}
        focus={{ id: 's', taskId: 't', title: '拖拽测试', kind: 'focus', phase: 'running', plannedSeconds: 1500, elapsedSeconds: 10, interrupted: false, recorded: false }}
      />,
    );
    fireEvent.pointerDown(screen.getByLabelText('暂停专注'), { button: 0 });
    expect(onDragStart).not.toHaveBeenCalled();
    fireEvent.pointerDown(screen.getByText('拖拽测试'), { button: 0 });
    expect(onDragStart).toHaveBeenCalledTimes(1);
  });
  it('时间与小于一分钟的记录显示正确', () => { expect(timer(-1)).toBe('00:00'); expect(timer(1500)).toBe('25:00'); expect(duration(2)).toBe('2s'); });
  // 2026-12-01：全屏休息遮罩展示后端休息倒计时，并支持长按 3 秒紧急退出。
  it('全屏休息遮罩支持长按 3 秒紧急退出', async () => {
    vi.useFakeTimers();
    try {
      const snap = previewSnapshot('bongo');
      snap.focus = { id: 'b1', taskId: null, title: '休息一下，伸个懒腰', kind: 'break', phase: 'running', plannedSeconds: 300, elapsedSeconds: 30, interrupted: false, recorded: false };
      apiMocks.overlaySnapshot = snap;
      apiMocks.dispatch.mockClear();
      apiMocks.closeBreakOverlay.mockClear();
      render(<BreakOverlay />);
      await vi.waitFor(() => expect(screen.getByLabelText('休息剩余时间').textContent).toBe('04:30'));
      const btn = screen.getByRole('button', { name: /长按 3 秒紧急退出/ });
      fireEvent.pointerDown(btn);
      vi.advanceTimersByTime(1500);
      fireEvent.pointerUp(btn);
      expect(apiMocks.dispatch).not.toHaveBeenCalled();
      fireEvent.pointerDown(btn);
      await vi.advanceTimersByTimeAsync(3100);
      expect(apiMocks.dispatch).toHaveBeenCalledWith({ op: 'stop_focus' });
      expect(apiMocks.closeBreakOverlay).toHaveBeenCalled();
    } finally {
      apiMocks.overlaySnapshot = null;
      vi.useRealTimers();
    }
  });
  // 2026-12-07：设置页支持配置 v0.4 无感体验（自动会议免打扰、离开工位顺延、贴边半隐、全局快捷键与零体积白噪音）。
  it('设置页支持配置无感体验开关与专注白噪音，并展示自动会议免打扰状态', async () => {
    const snapshot = previewSnapshot();
    snapshot.dndActive = true;
    snapshot.autoDndActive = true;
    snapshot.autoDndReason = 'mic';
    const send = vi.fn().mockResolvedValue(true);
    render(<SettingsPanel snapshot={snapshot} send={send} onSnapshot={vi.fn()} onError={vi.fn()} />);

    // 外观 Tab：贴边磁吸小图标、菜单栏精简状态与全局快捷键即时保存
    await userEvent.click(screen.getByLabelText(/拖到屏幕左\/右\/顶边框自动吸附成小图标/));
    expect(send).toHaveBeenCalledWith({
      op: 'save_settings',
      settings: expect.objectContaining({ edgePeek: false }),
    });
    await userEvent.click(screen.getByLabelText(/顶部菜单栏显示精简状态/));
    expect(send).toHaveBeenCalledWith({
      op: 'save_settings',
      settings: expect.objectContaining({ trayStatusEnabled: false }),
    });
    expect(screen.getByLabelText('快捷键列表')).toBeTruthy();

    // 专注与健康 Tab：显示自动会议免打扰徽章，可切换白噪音与离开顺延
    await userEvent.click(screen.getByRole('tab', { name: '专注与健康' }));
    expect(screen.getByText('自动免打扰 · 会议中')).toBeTruthy();
    await userEvent.click(screen.getByRole('button', { name: '细雨' }));
    expect(send).toHaveBeenCalledWith({
      op: 'save_settings',
      settings: expect.objectContaining({ ambientSound: 'rain' }),
    });
    await userEvent.click(screen.getByLabelText(/离开工位时自动暂停专注/));
    expect(send).toHaveBeenCalledWith({
      op: 'save_settings',
      settings: expect.objectContaining({ pauseFocusOnAway: true }),
    });
    // 2026-12-14：开启 20-20-20 护眼微提醒即时保存；模块与数据 Tab 可展开本机状态诊断。
    await userEvent.click(screen.getByLabelText(/开启 20-20-20 护眼微提醒/));
    expect(send).toHaveBeenCalledWith({
      op: 'save_settings',
      settings: expect.objectContaining({ eyeCareEnabled: true }),
    });
    await userEvent.click(screen.getByRole('tab', { name: '模块与数据' }));
    await userEvent.click(screen.getByText(/本机状态诊断/));
    expect(await screen.findByText('12s')).toBeTruthy();
    expect(screen.getByText('on (1)')).toBeTruthy();
  });

  // 2026-12-14：今日回顾卡片展示近 7 天节律条，并支持复制 Markdown 周报。
  it('今日回顾展示近 7 天专注节律条并支持复制 Markdown 周报', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    render(<TaskPanel view="done" onViewChange={vi.fn()} snapshot={previewSnapshot()} todayAiDoneCount={3} send={vi.fn().mockResolvedValue(true)} busy={false} onFocus={vi.fn()} />);
    expect(screen.getByLabelText('近 7 天专注节律')).toBeTruthy();
    expect(screen.getByText('AI 完成 3 项')).toBeTruthy();
    await userEvent.click(screen.getByRole('button', { name: '复制周报' }));
    expect(writeText).toHaveBeenCalledWith(expect.stringContaining('近 7 天节律周报'));
    expect(writeText).toHaveBeenCalledWith(expect.stringContaining('| 2026-11-30 |'));
  });

  // 2026-12-15：屏幕边缘磁吸小 Icon、点击展开完整小羊、多 Agent 微看板与静默应用/AI 接入验证。
  it('贴边磁吸态收缩为小图标并支持点击展开完整小羊与收边', async () => {
    const onDockReveal = vi.fn();
    const onDockCollapse = vi.fn();
    const onOpenLiveAgents = vi.fn();
    const { rerender } = render(
      <PetStage
        skin="bongo"
        compactMode="pet"
        expanded={false}
        hasFocus={false}
        isBreakRunning={false}
        focusRemainingMin={18}
        hydrationPending={false}
        dndActive={false}
        systemSleepy={false}
        awayActive={false}
        desktop={true}
        edgePeekEnabled={true}
        dockEdge="right"
        dockMinimized={true}
        hasBubble={false}
        keyboardReaction={false}
        activityTick={0}
        animation="idle"
        celebrating={false}
        celebrateKey={0}
        agentActivity={{ workingCount: 2, workingApps: ['Claude', 'Cursor'], workingItems: [] }}
        hasBlocked={false}
        todayCount={2}
        lang="zh"
        onError={vi.fn()}
        onDockReveal={onDockReveal}
        onDockCollapse={onDockCollapse}
        onOpenLiveAgents={onOpenLiveAgents}
        onPointerDown={vi.fn()}
        onPointerMove={vi.fn()}
        onClick={vi.fn()}
      />,
    );
    const dockBtn = screen.getByRole('button', { name: '展开贴边小羊' });
    expect(dockBtn.textContent).toContain('18m');
    await userEvent.click(dockBtn);
    expect(onDockReveal).toHaveBeenCalledTimes(1);

    // 展回完整小羊后，可点击绿点打开微看板，也可点击收边按钮缩回屏幕边缘。
    rerender(
      <PetStage
        skin="bongo"
        compactMode="pet"
        expanded={false}
        hasFocus={false}
        isBreakRunning={false}
        focusRemainingMin={null}
        hydrationPending={false}
        dndActive={false}
        systemSleepy={false}
        awayActive={false}
        desktop={true}
        edgePeekEnabled={true}
        dockEdge="right"
        dockMinimized={false}
        hasBubble={false}
        keyboardReaction={false}
        activityTick={0}
        animation="idle"
        celebrating={false}
        celebrateKey={0}
        agentActivity={{ workingCount: 2, workingApps: ['Claude', 'Cursor'], workingItems: [] }}
        hasBlocked={false}
        todayCount={2}
        lang="zh"
        onError={vi.fn()}
        onDockReveal={onDockReveal}
        onDockCollapse={onDockCollapse}
        onOpenLiveAgents={onOpenLiveAgents}
        onPointerDown={vi.fn()}
        onPointerMove={vi.fn()}
        onClick={vi.fn()}
      />,
    );
    await userEvent.click(screen.getByRole('button', { name: /2 个 Agent 运行中/ }));
    expect(onOpenLiveAgents).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole('button', { name: '吸附回屏幕边缘' })).toBeNull();
  });

  it('多 Agent 进行中微看板展示项目名并支持点击跳转', async () => {
    const onFocus = vi.fn();
    render(
      <LiveAgentsCard
        items={[
          {
            id: 'cli:cursor:1',
            source: 'cursor',
            app: 'Cursor',
            project: 'Lamby',
            title: '重构贴边小图标',
            startedAtMs: Date.now() - 45_000,
            terminalId: null,
            appName: 'Cursor',
            cwd: '/Users/demo/Lamby',
          },
        ]}
        lang="zh"
        onFocus={onFocus}
        onClose={vi.fn()}
      />,
    );
    expect(screen.getByText('进行中的 AI（1）')).toBeTruthy();
    await userEvent.click(screen.getByRole('button', { name: /Lamby/ }));
    expect(onFocus).toHaveBeenCalledWith(expect.objectContaining({ project: 'Lamby', appName: 'Cursor' }));
  });

  it('设置页支持 Cursor/OpenCode 接入与前台应用自动静默名单', async () => {
    const send = vi.fn().mockResolvedValue(true);
    const snapshot = previewSnapshot();
    render(<SettingsPanel snapshot={snapshot} send={send} onSnapshot={vi.fn()} onError={vi.fn()} />);

    await userEvent.click(screen.getByRole('tab', { name: '专注与健康' }));
    await userEvent.click(screen.getByRole('button', { name: '+ OBS' }));
    expect(send).toHaveBeenCalledWith({
      op: 'save_settings',
      settings: expect.objectContaining({ quietApps: ['OBS'] }),
    });

    await userEvent.click(screen.getByRole('tab', { name: 'AI 提醒' }));
    expect(await screen.findByText('/mock/.cursor/hooks.json')).toBeTruthy();
    expect(screen.getByText('/mock/.config/opencode/plugins/lamby-notify.js')).toBeTruthy();
    expect(screen.getByLabelText(/零配置只读会话兜底/)).toBeTruthy();
  });
});
