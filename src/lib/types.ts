// 2026-11-30：前后端快照协议，视图归属与累计统计均由 Rust 提供。
// 2026-12-03：扩展可选模块开关、提示音、首次引导态、会议免打扰、快速专注与 Claude Code 接入协议。
// 2026-12-14：支持内置双形象（pixel/bongo）与本地自定义皮肤包（custom:<slug>）。
export type Skin = 'pixel' | 'bongo' | `custom:${string}`;
export interface CustomSkinFrames {
  idle: string;
  tapL: string;
  tapR: string;
  cup: string;
  celebrate: string;
  sleepy: string;
}
export interface CustomSkin {
  id: `custom:${string}`;
  name: string;
  frames: CustomSkinFrames;
}
export interface HitRect { x: number; y: number; width: number; height: number }
export interface DiagnosticsSnapshot {
  idleSeconds: number;
  screenLocked: boolean;
  displaySleepPrevented: boolean;
  meetingReason: string | null;
  frontmostApp: string | null;
  autoDndReason: string | null;
  awayActive: boolean;
  systemSleepy: boolean;
  activeTimer: boolean;
  herdrPollSecs: number;
  workingCount: number;
  hitRegionsCount: number;
  clickThroughActive: boolean;
  dockEdge: DockEdge;
}
export type View = 'today' | 'week' | 'upcoming' | 'inbox' | 'done';
export type FocusEndAction = 'none' | 'overlay' | 'lock_screen';
export type DndMode = 'off' | '1h' | 'indefinite';
export type Language = 'zh' | 'en';
export type AmbientSound = 'off' | 'rain' | 'brown' | 'fireplace';
// 2026-12-15：支持左/右/顶三边磁吸，靠近边框自动收缩为极简贴边小 Icon。
export type DockEdge = 'left' | 'right' | 'top' | null;
export interface Settings {
  skin: Skin; compactMode: 'pet' | 'capsule'; alwaysOnTop: boolean;
  hydrationEnabled: boolean; hydrationIntervalMinutes: number; hydrationStart: string;
  hydrationEnd: string; weekdaysOnly: boolean; deferDuringFocus: boolean;
  focusMinutes: number; breakMinutes: number; keyboardReaction: boolean; notificationsEnabled: boolean;
  // 2026-12-01：专注结束后动作（仅提醒 / 全屏休息遮罩 / 强制系统锁屏）。
  focusEndAction: FocusEndAction;
  // 2026-12-03：可选扩展模块显隐、克制提示音、首次引导态、会议免打扰与中英文语言配置。
  showRoutines: boolean;
  showVocabulary: boolean;
  showAnniversaries: boolean;
  soundEnabled: boolean;
  onboardingDone: boolean;
  dndMode: DndMode;
  dndUntil: string | null;
  language: Language;
  // 2026-12-07：v0.4 无感体验配置（自动会议免打扰、离开工位重置、贴边半隐、全局快捷键、零体积专注白噪音）。
  autoMeetingDnd: boolean;
  idleResetEnabled: boolean;
  idleResetMinutes: number;
  pauseFocusOnAway: boolean;
  edgePeek: boolean;
  globalShortcuts: boolean;
  ambientSound: AmbientSound;
  ambientVolume: number;
  ambientOnlyDuringFocus: boolean;
  // 2026-12-14：可选 20-20-20 护眼微提醒。
  eyeCareEnabled: boolean;
  eyeCareIntervalMinutes: number;
  // 2026-12-15：顶部菜单栏极简常驻状态与前台应用自动静默名单。
  trayStatusEnabled: boolean;
  quietApps: string[];
}
export interface FocusEndPrompt { mode: 'overlay' | 'lock_screen'; remainingSeconds: number; taskTitle: string }
// 2026-12-01：任务支持独立专注时长、独立休息时长、独立专注结束动作、阳历/阴历纪念日与提前提醒设置。
export type CalendarKind = 'solar' | 'lunar';
export interface TaskDraft { title: string; plannedDate: string | null; important: boolean; note: string; repeatRule: 'none' | 'daily' | 'weekdays' | 'weekly' | 'yearly'; focusMinutes?: number | null; breakMinutes?: number | null; focusEndAction?: FocusEndAction | null; calendar?: CalendarKind | null; lunarMonth?: number | null; lunarDay?: number | null; remindDaysBefore?: number | null; remindTime?: string | null }
export interface Task extends TaskDraft { id: string; ruleId: string | null; completedAt: string | null; completedDate: string | null; archived: boolean; createdAt: string; focusSeconds: number }
export interface Focus { id: string; taskId: string | null; title: string; kind: 'focus' | 'break'; phase: 'running' | 'paused' | 'finished'; plannedSeconds: number; elapsedSeconds: number; interrupted: boolean; recorded: boolean; endAction?: FocusEndAction | null; breakMinutes?: number | null }
export interface EyeCare { pending: boolean; nextAt: string }
export interface DailyStat { date: string; completedTasks: number; focusSeconds: number; waterCount: number }
export interface TickState {
  today: string;
  focus: Focus | null;
  focusEndPrompt: FocusEndPrompt | null;
  hydration: { pending: boolean; nextAt: string; paused: boolean };
  eyeCare: EyeCare;
  reminder: Reminder | null;
  dndActive: boolean;
  autoDndActive: boolean;
  autoDndReason: string | null;
  awayActive: boolean;
  systemSleepy: boolean;
  todayFocusSeconds: number;
  dndMode: DndMode;
  dndUntil: string | null;
}
export interface Snapshot {
  routines:{plans:RoutinePlan[];days:RoutineDay[]};
  vocabulary:{words:Word[];due:string[];history:Review[];preferences:ReviewPreferences;reviewedToday:number;learned:number};
  reminder:Reminder|null;
  dndActive: boolean;
  autoDndActive: boolean;
  autoDndReason: string | null;
  awayActive: boolean;
  systemSleepy: boolean;
  today: string; tasks: Task[]; archivedTasks: Task[]; views: Record<View, string[]>; settings: Settings;
  focus: Focus | null; focusEndPrompt: FocusEndPrompt | null; hydration: { pending: boolean; nextAt: string; paused: boolean };
  eyeCare: EyeCare;
  stats: { completedTasks: number; focusSeconds: number; waterCount: number };
  weeklyStats: DailyStat[];
  dailyNote: string;
}
export type Action =
  | {op:'save_routine';id:string|null;draft:RoutineDraft}
  | {op:'routine_day';id:string;date:string;status:'pending'|'skipped'|'completed';time:string}
  | {op:'save_word';id:string|null;draft:WordDraft}
  | {op:'import_words';text:string}
  | {op:'archive_word';id:string;archived:boolean}
  | {op:'review_word';id:string;grade:'forget'|'fuzzy'|'remember'}
  | {op:'save_review_preferences';preferences:ReviewPreferences}
  | {op:'dismiss_reminder';snooze:boolean}
  | { op: 'create_task'; draft: TaskDraft } | { op: 'update_task'; id: string; draft: TaskDraft }
  | { op: 'toggle_task' | 'archive_task' | 'restore_task'; id: string } | { op: 'start_focus'; taskId: string }
  | { op: 'start_quick_focus'; minutes?: number | null; title?: string | null }
  | { op: 'save_settings'; settings: Settings } | { op: 'save_note'; text: string }
  | { op: 'pause_reminders'; paused: boolean }
  | { op: 'set_dnd'; mode: DndMode }
  | { op: 'extend_focus'; minutes: number }
  | { op: 'dismiss_focus_end_prompt' | 'trigger_focus_end_now' }
  | { op: 'move_overdue' | 'pause_focus' | 'resume_focus' | 'stop_focus' | 'complete_focused_task' | 'continue_focus' | 'start_break' | 'confirm_drink' | 'snooze_drink' | 'confirm_eye_care' | 'snooze_eye_care' };
export type Send = (action: Action) => Promise<boolean>;
// 2026-11-30：固定计划与词库协议；计划记录和复习间隔由 Rust 统一生成。
export interface RoutineDraft {title:string;note:string;startDate:string;time:string;weekdays:number[];focusMinutes:number;remind:boolean;active:boolean}
export interface RoutinePlan {id:string;draft:RoutineDraft;expected:number;completed:number;skipped:number}
export interface RoutineDay {ruleId:string;taskId:string|null;date:string;title:string;time:string;status:'completed'|'skipped'|'pending'|'unrecorded'|'scheduled'}
export interface WordDraft {text:string;meaning:string;example:string;tag:string}
export interface Word {id:string;draft:WordDraft;normalized:string;stage:number;dueAt:string;archived:boolean;createdAt:string}
export interface ReviewPreferences {enabled:boolean;intervalMinutes:number;start:string;end:string;dailyLimit:number;batchSize:number}
export interface Review {id:string;wordId:string;grade:'forget'|'fuzzy'|'remember';at:string;nextAt:string}
export interface Reminder {kind:'routine'|'vocabulary'|'task_today'|'task_upcoming';id:string;title:string;nextAt:string}
// 2026-12-01：外部任务提醒与工具接入协议（Herdr / Codex / Gemini / Claude / Cursor / OpenCode / CLI）。
export type IntegrationTool = 'codex' | 'gemini' | 'claude' | 'cursor' | 'opencode';
export interface ExternalAlert {id:string;source:string;status:string;title:string;body:string;context?:string;terminalId:string|null;appName?:string|null;cwd?:string|null;durationSecs?:number|null;createdAt:string}
export interface WorkingAgent {id:string;source:string;app:string;project:string;title:string;startedAtMs:number;terminalId:string|null;appName?:string|null;cwd?:string|null}
export interface AgentActivity {workingCount:number;workingApps:string[];workingItems?:WorkingAgent[]}
export interface IntegrationConfig {enabled:boolean;herdrWatch:boolean;customHerdrBin:string;customCodexConfig:string;customGeminiHooks:string;customClaudeSettings:string;customCursorHooks?:string;customOpencodePlugin?:string;passiveSessionWatch?:boolean}
export interface IntegrationStatus {
  config:IntegrationConfig;notifyScript:string;herdrBin:string|null;herdrRunning:boolean;
  codexConfigPath:string;codexDetected:boolean;codexConnected:boolean;
  geminiHooksPath:string;geminiDetected:boolean;geminiConnected:boolean;
  claudeSettingsPath:string;claudeDetected:boolean;claudeConnected:boolean;
  cursorHooksPath?:string;cursorDetected?:boolean;cursorConnected?:boolean;
  opencodePluginPath?:string;opencodeDetected?:boolean;opencodeConnected?:boolean;
}
