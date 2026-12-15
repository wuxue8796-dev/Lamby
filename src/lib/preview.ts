// 2026-11-30：仅开发时显式开启的只读视觉预览，不模拟保存或后台计时。
// 2026-12-03：补充新设置字段与免打扰状态默认值，保持预览与测试快照字段一致。
import type { Snapshot, Skin } from './types';
export function previewSnapshot(skin: Skin = 'bongo'): Snapshot {
  return {
    routines:{plans:[],days:[]},reminder:null,dndActive:false,
    autoDndActive:false,autoDndReason:null,awayActive:false,systemSleepy:false,
    vocabulary:{words:[{id:'habit',normalized:'habit',draft:{text:'habit',meaning:'习惯',example:'A small habit can make a difference.',tag:'日常'},stage:0,dueAt:'2026-11-30T09:00:00+08:00',createdAt:'2026-11-30T09:00:00+08:00',archived:false}],due:['habit'],history:[],preferences:{enabled:true,intervalMinutes:120,start:'09:00',end:'21:00',dailyLimit:3,batchSize:5},reviewedToday:0,learned:0},
    today: '2026-11-30',
    settings: {
      skin, compactMode: 'pet', alwaysOnTop: true,
      hydrationEnabled: true, hydrationIntervalMinutes: 45, hydrationStart: '09:00', hydrationEnd: '18:00',
      weekdaysOnly: true, deferDuringFocus: true, focusMinutes: 25, breakMinutes: 5,
      keyboardReaction: false, notificationsEnabled: false, focusEndAction: 'none',
      showRoutines: true, showVocabulary: true, showAnniversaries: true, soundEnabled: false, onboardingDone: true,
      dndMode: 'off', dndUntil: null, language: 'zh',
      autoMeetingDnd: true, idleResetEnabled: true, idleResetMinutes: 5, pauseFocusOnAway: false,
      edgePeek: true, globalShortcuts: true, ambientSound: 'off', ambientVolume: 35, ambientOnlyDuringFocus: true,
      eyeCareEnabled: false, eyeCareIntervalMinutes: 20,
      trayStatusEnabled: true, quietApps: [],
    },
    tasks: [
      { id: 'preview-1', title: '整理今天要做的事', plannedDate: '2026-11-30', important: true, note: '', repeatRule: 'none', ruleId: null, completedAt: null, completedDate: null, archived: false, createdAt: '2026-11-30T09:00:00+08:00', focusSeconds: 1500 },
      { id: 'preview-2', title: '给自己留一点专注时间', plannedDate: '2026-11-30', important: false, note: '', repeatRule: 'none', ruleId: null, completedAt: null, completedDate: null, archived: false, createdAt: '2026-11-30T09:01:00+08:00', focusSeconds: 0 },
    ], archivedTasks: [], views: { today: ['preview-1', 'preview-2'], week: ['preview-1', 'preview-2'], upcoming: [], inbox: [], done: [] },
    focus: null, focusEndPrompt: null, hydration: { pending: false, nextAt: '2026-11-30T11:45:00+08:00', paused: false },
    eyeCare: { pending: false, nextAt: '2026-11-30T10:20:00+08:00' },
    stats: { completedTasks: 0, focusSeconds: 1500, waterCount: 2 },
    weeklyStats: [
      { date: '2026-11-24', completedTasks: 2, focusSeconds: 3000, waterCount: 4 },
      { date: '2026-11-25', completedTasks: 3, focusSeconds: 4500, waterCount: 5 },
      { date: '2026-11-26', completedTasks: 1, focusSeconds: 1500, waterCount: 3 },
      { date: '2026-11-27', completedTasks: 4, focusSeconds: 5400, waterCount: 6 },
      { date: '2026-11-28', completedTasks: 0, focusSeconds: 0, waterCount: 1 },
      { date: '2026-11-29', completedTasks: 2, focusSeconds: 2700, waterCount: 3 },
      { date: '2026-11-30', completedTasks: 0, focusSeconds: 1500, waterCount: 2 },
    ],
    dailyNote: '',
  };
}
