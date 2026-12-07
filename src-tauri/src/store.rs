// 2026-11-30：全部业务语义的唯一入口，前端仅提交动作和显示快照。
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveTime, Timelike, Weekday};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use uuid::Uuid;
pub type Result<T> = std::result::Result<T, String>;
pub(crate) fn db<T>(value: rusqlite::Result<T>) -> Result<T> {
    value.map_err(|e| format!("本地数据操作失败：{e}"))
}
pub(crate) fn id() -> String {
    Uuid::new_v4().to_string()
}

fn default_focus_end_action() -> String {
    "none".into()
}

fn default_true() -> bool {
    true
}

fn default_dnd_mode() -> String {
    "off".into()
}

fn default_language() -> String {
    "zh".into()
}

fn default_idle_reset_minutes() -> i64 {
    5
}

fn default_ambient_sound() -> String {
    "off".into()
}

fn default_ambient_volume() -> i64 {
    35
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub skin: String,
    pub compact_mode: String,
    pub always_on_top: bool,
    pub hydration_enabled: bool,
    pub hydration_interval_minutes: i64,
    pub hydration_start: String,
    pub hydration_end: String,
    pub weekdays_only: bool,
    pub defer_during_focus: bool,
    pub focus_minutes: i64,
    pub break_minutes: i64,
    pub keyboard_reaction: bool,
    pub notifications_enabled: bool,
    // 2026-12-01：专注结束后动作（none 仅提醒 / overlay 全屏休息遮罩 / lock_screen 强制系统锁屏）。
    #[serde(default = "default_focus_end_action")]
    pub focus_end_action: String,
    // 2026-12-03：可选扩展模块显隐开关、克制提示音、首次引导完成态与会议免打扰配置（旧库与旧备份自动向前兼容）。
    #[serde(default = "default_true")]
    pub show_routines: bool,
    #[serde(default = "default_true")]
    pub show_vocabulary: bool,
    #[serde(default = "default_true")]
    pub show_anniversaries: bool,
    #[serde(default)]
    pub sound_enabled: bool,
    #[serde(default = "default_true")]
    pub onboarding_done: bool,
    #[serde(default = "default_dnd_mode")]
    pub dnd_mode: String,
    #[serde(default)]
    pub dnd_until: Option<String>,
    // 2026-12-03：界面语言偏好（zh 简体中文 / en English），旧库与旧备份默认 zh 向前兼容。
    #[serde(default = "default_language")]
    pub language: String,
    // 2026-12-07：v0.4 无感体验配置（自动会议免打扰、离开工位顺延、贴边半隐、全局快捷键、零体积专注白噪音）。
    #[serde(default = "default_true")]
    pub auto_meeting_dnd: bool,
    #[serde(default = "default_true")]
    pub idle_reset_enabled: bool,
    #[serde(default = "default_idle_reset_minutes")]
    pub idle_reset_minutes: i64,
    #[serde(default)]
    pub pause_focus_on_away: bool,
    #[serde(default = "default_true")]
    pub edge_peek: bool,
    #[serde(default = "default_true")]
    pub global_shortcuts: bool,
    #[serde(default = "default_ambient_sound")]
    pub ambient_sound: String,
    #[serde(default = "default_ambient_volume")]
    pub ambient_volume: i64,
    #[serde(default = "default_true")]
    pub ambient_only_during_focus: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            skin: "bongo".into(),
            compact_mode: "pet".into(),
            always_on_top: true,
            hydration_enabled: true,
            hydration_interval_minutes: 45,
            hydration_start: "09:00".into(),
            hydration_end: "18:00".into(),
            weekdays_only: true,
            defer_during_focus: true,
            focus_minutes: 25,
            break_minutes: 5,
            keyboard_reaction: false,
            notifications_enabled: false,
            focus_end_action: default_focus_end_action(),
            show_routines: true,
            show_vocabulary: true,
            show_anniversaries: true,
            sound_enabled: false,
            onboarding_done: true,
            dnd_mode: default_dnd_mode(),
            dnd_until: None,
            language: default_language(),
            auto_meeting_dnd: true,
            idle_reset_enabled: true,
            idle_reset_minutes: default_idle_reset_minutes(),
            pause_focus_on_away: false,
            edge_peek: true,
            global_shortcuts: true,
            ambient_sound: default_ambient_sound(),
            ambient_volume: default_ambient_volume(),
            ambient_only_during_focus: true,
        }
    }
}
impl Settings {
    fn validate(&self) -> Result<()> {
        if !["pixel", "bongo"].contains(&self.skin.as_str())
            || !["pet", "capsule"].contains(&self.compact_mode.as_str())
        {
            return Err("请选择有效的小羊形象和桌面模式".into());
        }
        if !["none", "overlay", "lock_screen"].contains(&self.focus_end_action.as_str()) {
            return Err("请选择有效的专注结束方式".into());
        }
        if !["off", "1h", "indefinite"].contains(&self.dnd_mode.as_str()) {
            return Err("请选择有效的免打扰模式".into());
        }
        if !["zh", "en"].contains(&self.language.as_str()) {
            return Err("请选择有效的界面语言（zh / en）".into());
        }
        if !["off", "rain", "brown", "fireplace"].contains(&self.ambient_sound.as_str()) {
            return Err("请选择有效的专注白噪音类型".into());
        }
        if !(0..=100).contains(&self.ambient_volume) {
            return Err("白噪音音量需在 0–100 之间".into());
        }
        if !(1..=60).contains(&self.idle_reset_minutes) {
            return Err("离开工位阈值需为 1–60 分钟".into());
        }
        if let Some(until) = &self.dnd_until {
            DateTime::parse_from_rfc3339(until).map_err(|_| "免打扰截止时间无效")?;
        }
        if !(1..=240).contains(&self.focus_minutes)
            || !(1..=120).contains(&self.break_minutes)
            || !(1..=1440).contains(&self.hydration_interval_minutes)
        {
            return Err("请填写有效的分钟数：专注 1–240，休息 1–120，喝水间隔 1–1440".into());
        }
        let a = NaiveTime::parse_from_str(&self.hydration_start, "%H:%M")
            .map_err(|_| "开始时间格式应为 HH:MM")?;
        let b = NaiveTime::parse_from_str(&self.hydration_end, "%H:%M")
            .map_err(|_| "结束时间格式应为 HH:MM")?;
        if a >= b {
            return Err("提醒结束时间应晚于开始时间".into());
        }
        Ok(())
    }
}

// 2026-12-01：任务级扩展元数据（独立专注时长、独立休息时长、专注结束动作、公历/阴历设置、提前提醒），存于 features 表保证备份兼容。
#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskMeta {
    #[serde(default)]
    pub focus_minutes: Option<i64>,
    #[serde(default)]
    pub break_minutes: Option<i64>,
    #[serde(default)]
    pub focus_end_action: Option<String>,
    #[serde(default)]
    pub calendar: Option<String>,
    #[serde(default)]
    pub lunar_month: Option<u8>,
    #[serde(default)]
    pub lunar_day: Option<u8>,
    #[serde(default)]
    pub remind_days_before: Option<i64>,
    #[serde(default)]
    pub remind_time: Option<String>,
}
impl TaskMeta {
    pub fn is_empty(&self) -> bool {
        self.focus_minutes.is_none()
            && self.break_minutes.is_none()
            && self.focus_end_action.is_none()
            && self.calendar.is_none()
            && self.lunar_month.is_none()
            && self.lunar_day.is_none()
            && self.remind_days_before.is_none()
            && self.remind_time.is_none()
    }
    pub fn validate(&self) -> Result<()> {
        if let Some(m) = self.focus_minutes {
            if !(1..=240).contains(&m) {
                return Err("任务专注时长需为 1–240 分钟".into());
            }
        }
        if let Some(b) = self.break_minutes {
            if !(1..=120).contains(&b) {
                return Err("任务休息时长需为 1–120 分钟".into());
            }
        }
        if let Some(action) = self.focus_end_action.as_deref() {
            if !["none", "overlay", "lock_screen"].contains(&action) {
                return Err("请选择有效的任务专注结束方式".into());
            }
        }
        if let Some(cal) = self.calendar.as_deref() {
            if !["solar", "lunar"].contains(&cal) {
                return Err("请选择阳历或阴历".into());
            }
            if cal == "lunar" {
                let m = self.lunar_month.ok_or("请选择阴历月份")?;
                let d = self.lunar_day.ok_or("请选择阴历日期")?;
                if !(1..=12).contains(&m) || !(1..=30).contains(&d) {
                    return Err("请选择有效的阴历月日（正月至腊月、初一至三十）".into());
                }
            }
        }
        if let Some(days) = self.remind_days_before {
            if !(0..=30).contains(&days) {
                return Err("提前提醒天数需为 0–30 天".into());
            }
            let time = self
                .remind_time
                .as_deref()
                .ok_or("开启提醒需要填写提醒时间（HH:MM）")?;
            NaiveTime::parse_from_str(time, "%H:%M").map_err(|_| "提醒时间格式应为 HH:MM")?;
        } else if let Some(time) = self.remind_time.as_deref() {
            if !time.trim().is_empty() {
                NaiveTime::parse_from_str(time, "%H:%M").map_err(|_| "提醒时间格式应为 HH:MM")?;
            }
        }
        Ok(())
    }
}

// 2026-12-01：每年重复日期计算（闰年 2 月 29 日在平年平滑落到 2 月 28 日）。
pub fn yearly_date_for_year(anchor: NaiveDate, year: i32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, anchor.month(), anchor.day())
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(year, anchor.month(), 28).unwrap())
}

pub fn next_yearly_occurrence(anchor: NaiveDate, today: NaiveDate) -> NaiveDate {
    if anchor >= today {
        return anchor;
    }
    let this_year = yearly_date_for_year(anchor, today.year());
    if this_year >= today {
        this_year
    } else {
        yearly_date_for_year(anchor, today.year() + 1)
    }
}

// 2026-12-01：单一日期计算入口：阳历/阴历纪念日与普通任务统一在此解析下次公历日期。
pub fn next_task_occurrence(task: &Task, today: NaiveDate) -> Option<NaiveDate> {
    let planned = task
        .planned_date
        .as_deref()
        .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());
    if task.repeat_rule == "yearly" {
        if task.calendar.as_deref() == Some("lunar") {
            let (Some(m), Some(d)) = (task.lunar_month, task.lunar_day) else {
                return planned;
            };
            let floor = planned.map(|p| p.max(today)).unwrap_or(today);
            return crate::lunar::next_lunar_occurrence(m, d, floor);
        }
        return planned.map(|p| next_yearly_occurrence(p, today));
    }
    planned
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TaskDraft {
    pub title: String,
    pub planned_date: Option<String>,
    pub important: bool,
    pub note: String,
    pub repeat_rule: String,
    #[serde(default)]
    pub focus_minutes: Option<i64>,
    #[serde(default)]
    pub break_minutes: Option<i64>,
    #[serde(default)]
    pub focus_end_action: Option<String>,
    #[serde(default)]
    pub calendar: Option<String>,
    #[serde(default)]
    pub lunar_month: Option<u8>,
    #[serde(default)]
    pub lunar_day: Option<u8>,
    #[serde(default)]
    pub remind_days_before: Option<i64>,
    #[serde(default)]
    pub remind_time: Option<String>,
}
impl TaskDraft {
    fn is_lunar(&self) -> bool {
        self.calendar.as_deref() == Some("lunar")
    }
    fn resolved_planned_date(&self, today: NaiveDate) -> Result<Option<String>> {
        if self.is_lunar() {
            let m = self.lunar_month.ok_or("请选择阴历月份")?;
            let d = self.lunar_day.ok_or("请选择阴历日期")?;
            let next = crate::lunar::next_lunar_occurrence(m, d, today)
                .ok_or("暂不支持该年份的阴历换算")?;
            Ok(Some(next.to_string()))
        } else {
            Ok(self.planned_date.clone())
        }
    }
    fn meta(&self) -> TaskMeta {
        let is_lunar = self.is_lunar();
        TaskMeta {
            focus_minutes: self.focus_minutes,
            break_minutes: self.break_minutes,
            focus_end_action: self.focus_end_action.clone(),
            calendar: if is_lunar { Some("lunar".into()) } else { None },
            lunar_month: if is_lunar { self.lunar_month } else { None },
            lunar_day: if is_lunar { self.lunar_day } else { None },
            remind_days_before: self.remind_days_before,
            remind_time: if self.remind_days_before.is_some() {
                self.remind_time.clone()
            } else {
                None
            },
        }
    }
    fn validate(&self) -> Result<()> {
        if self.title.trim().is_empty() || self.title.chars().count() > 200 {
            return Err("任务标题需为 1–200 个字".into());
        }
        if self.note.chars().count() > 5000 {
            return Err("任务备注最多 5000 个字".into());
        }
        if let Some(d) = &self.planned_date {
            NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| "请选择有效的计划日期")?;
        }
        if !["none", "daily", "weekdays", "weekly", "yearly"].contains(&self.repeat_rule.as_str()) {
            return Err("重复规则无效".into());
        }
        if self.is_lunar() {
            if self.repeat_rule != "yearly" {
                return Err("阴历日期仅用于每年重复的生日或节日".into());
            }
        } else {
            if self.repeat_rule != "none" && self.planned_date.is_none() {
                return Err("重复任务需要先选择计划日期".into());
            }
            if self.remind_days_before.is_some() && self.planned_date.is_none() {
                return Err("设置提前提醒需要先选择计划日期".into());
            }
        }
        self.meta().validate()?;
        Ok(())
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub title: String,
    pub planned_date: Option<String>,
    pub important: bool,
    pub note: String,
    pub repeat_rule: String,
    pub rule_id: Option<String>,
    pub completed_at: Option<String>,
    pub completed_date: Option<String>,
    pub archived: bool,
    pub created_at: String,
    pub focus_seconds: i64,
    #[serde(default)]
    pub focus_minutes: Option<i64>,
    #[serde(default)]
    pub break_minutes: Option<i64>,
    #[serde(default)]
    pub focus_end_action: Option<String>,
    #[serde(default)]
    pub calendar: Option<String>,
    #[serde(default)]
    pub lunar_month: Option<u8>,
    #[serde(default)]
    pub lunar_day: Option<u8>,
    #[serde(default)]
    pub remind_days_before: Option<i64>,
    #[serde(default)]
    pub remind_time: Option<String>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Focus {
    pub id: String,
    pub task_id: Option<String>,
    pub title: String,
    pub kind: String,
    pub phase: String,
    pub planned_seconds: i64,
    pub elapsed_seconds: i64,
    pub interrupted: bool,
    pub recorded: bool,
    #[serde(default)]
    pub recorded_seconds: i64,
    #[serde(default)]
    pub remainder_millis: i64,
    // 2026-12-01：任务级专注结束动作与休息时长覆盖（None 表示跟随全局设置）。
    #[serde(default)]
    pub end_action: Option<String>,
    #[serde(default)]
    pub break_minutes: Option<i64>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Hydration {
    pub pending: bool,
    pub next_at: DateTime<Local>,
    pub paused: bool,
}
#[derive(Serialize, Deserialize, Default)]
pub struct Views {
    pub today: Vec<String>,
    pub week: Vec<String>,
    pub upcoming: Vec<String>,
    pub inbox: Vec<String>,
    pub done: Vec<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub completed_tasks: i64,
    pub focus_seconds: i64,
    pub water_count: i64,
}
// 2026-12-01：专注结束后的 10 秒预告倒数状态（仅运行期生效，不落盘，避免重启误锁屏）。
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FocusEndPrompt {
    pub mode: String,
    pub remaining_seconds: i64,
    pub task_title: String,
    #[serde(skip)]
    pub remainder_millis: i64,
    #[serde(skip)]
    pub break_minutes: Option<i64>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub today: String,
    pub tasks: Vec<Task>,
    pub archived_tasks: Vec<Task>,
    pub views: Views,
    pub settings: Settings,
    pub focus: Option<Focus>,
    pub focus_end_prompt: Option<FocusEndPrompt>,
    pub hydration: Hydration,
    pub stats: Stats,
    pub daily_note: String,
    pub routines: crate::routines::Snapshot,
    pub vocabulary: crate::vocabulary::Snapshot,
    pub reminder: Option<crate::features::Reminder>,
    // 2026-12-03：由后端单一入口统一计算当前是否处于免打扰期，前端不自行解析时间判断。
    pub dnd_active: bool,
    // 2026-12-07：由后端无感传感单一入口派生的自动会议免打扰、离开工位与系统空闲打瞌睡状态。
    pub auto_dnd_active: bool,
    pub auto_dnd_reason: Option<String>,
    pub away_active: bool,
    pub system_sleepy: bool,
}
#[derive(Deserialize, Debug)]
#[serde(tag = "op", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum Action {
    SaveRoutine {
        id: Option<String>,
        draft: crate::routines::Draft,
    },
    RoutineDay {
        id: String,
        date: String,
        status: String,
        time: String,
    },
    SaveWord {
        id: Option<String>,
        draft: crate::vocabulary::Draft,
    },
    ImportWords {
        text: String,
    },
    ArchiveWord {
        id: String,
        archived: bool,
    },
    ReviewWord {
        id: String,
        grade: String,
    },
    SaveReviewPreferences {
        preferences: crate::vocabulary::Preferences,
    },
    DismissReminder {
        snooze: bool,
    },
    CreateTask {
        draft: TaskDraft,
    },
    UpdateTask {
        id: String,
        draft: TaskDraft,
    },
    ToggleTask {
        id: String,
    },
    ArchiveTask {
        id: String,
    },
    RestoreTask {
        id: String,
    },
    MoveOverdue,
    StartFocus {
        task_id: String,
    },
    // 2026-12-03：无任务一键快速专注（可自定义分钟与标题，省略时跟随全局专注时长）。
    StartQuickFocus {
        minutes: Option<i64>,
        title: Option<String>,
    },
    PauseFocus,
    ResumeFocus,
    StopFocus,
    CompleteFocusedTask,
    ContinueFocus,
    StartBreak,
    // 2026-12-01：专注结束预告期操作（延后指定分钟、跳过本次、立即执行锁屏/遮罩）。
    ExtendFocus {
        minutes: i64,
    },
    DismissFocusEndPrompt,
    TriggerFocusEndNow,
    ConfirmDrink,
    SnoozeDrink,
    SaveSettings {
        settings: Settings,
    },
    SaveNote {
        text: String,
    },
    PauseReminders {
        paused: bool,
    },
    // 2026-12-03：统一设置会议/投屏免打扰模式（off / 1h / indefinite）。
    SetDnd {
        mode: String,
    },
}
#[derive(Default)]
pub struct TickEvents {
    pub focus_finished: bool,
    pub break_finished: bool,
    pub open_break_overlay: bool,
    pub lock_screen: bool,
    pub water_due: bool,
}
#[derive(Serialize, Deserialize)]
struct Rule {
    id: String,
    title: String,
    note: String,
    important: bool,
    repeat_rule: String,
    anchor_date: String,
    active: bool,
}
#[derive(Serialize, Deserialize)]
struct Session {
    id: String,
    task_id: Option<String>,
    kind: String,
    seconds: i64,
    recorded_date: String,
    ended_at: String,
}
#[derive(Serialize, Deserialize)]
struct Drink {
    id: String,
    recorded_date: String,
    recorded_at: String,
}
#[derive(Serialize, Deserialize)]
struct Note {
    date: String,
    text: String,
}
#[derive(Serialize, Deserialize)]
struct Backup {
    version: u32,
    tasks: Vec<Task>,
    rules: Vec<Rule>,
    sessions: Vec<Session>,
    drinks: Vec<Drink>,
    notes: Vec<Note>,
    settings: Settings,
    #[serde(default)]
    features: Vec<crate::features::Record>,
}

pub struct Store {
    pub(crate) conn: Connection,
    pub settings: Settings,
    pub(crate) focus: Option<Focus>,
    pub(crate) focus_end_prompt: Option<FocusEndPrompt>,
    pending_focus_end_trigger: Option<String>,
    pub(crate) hydration: Hydration,
    last_tick: DateTime<Local>,
    last_date: NaiveDate,
    presence_tracker: crate::presence::PresenceTracker,
}
impl Store {
    pub fn open(path: &Path, now: DateTime<Local>) -> Result<Self> {
        {
            let conn = db(Connection::open(path))?;
            let version: i64 = db(conn.query_row("PRAGMA user_version", [], |r| r.get(0)))?;
            // 2026-11-30：通过 SQLite 在线备份快照保存 WAL 中的数据，迁移失败仍可恢复。
            if version > 0 && version < 2 {
                let directory = path.parent().unwrap_or(Path::new(".")).join("backups");
                std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
                let backup = directory.join(format!("before-v2-{}.sqlite3", id()));
                db(conn.execute("VACUUM INTO ?1", [backup.to_string_lossy().as_ref()]))?;
            }
            Self::init(conn, now)
        }
    }
    pub fn memory(now: DateTime<Local>) -> Result<Self> {
        Self::init(db(Connection::open_in_memory())?, now)
    }
    fn init(conn: Connection, now: DateTime<Local>) -> Result<Self> {
        db(conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;",
        ))?;
        let version: i64 = db(conn.query_row("PRAGMA user_version", [], |r| r.get(0)))?;
        if version > 2 {
            return Err("数据由较新版本创建，请安装最新版 Lamby".into());
        }
        if version == 0 {
            db(conn.execute_batch(include_str!("../migrations/001_initial.sql")))?;
        }
        if version < 2 {
            db(conn.execute_batch(concat!(
                "BEGIN;",
                include_str!("../migrations/002_features.sql"),
                "COMMIT;"
            )))?;
        }
        let loaded_settings: Option<Settings> = Self::load(&conn, "settings")?;
        let mut settings = loaded_settings.clone().unwrap_or_default();
        // 2026-12-03：仅全新初始化（未存过 settings 且无历史任务）展示 30 秒轻引导，老用户升级默认跳过。
        if loaded_settings.is_none() {
            let task_count: i64 =
                db(conn.query_row("SELECT COUNT(*) FROM tasks", [], |r| r.get(0)))?;
            if task_count == 0 {
                settings.onboarding_done = false;
            }
        }
        settings.validate()?;
        // 2026-11-30：数据库中的 JSON null 代表没有专注，不应反序列化为 Focus。
        let mut focus: Option<Focus> = Self::load::<Option<Focus>>(&conn, "focus")?.flatten();
        let previous_tick: DateTime<Local> = Self::load(&conn, "last_tick")?.unwrap_or(now);
        if let Some(f) = focus.as_mut() {
            if f.phase == "running" {
                f.phase = "paused".into();
                f.interrupted = true;
            }
        }
        let mut hydration: Hydration = Self::load(&conn, "hydration")?.unwrap_or(Hydration {
            pending: false,
            next_at: now + Duration::minutes(settings.hydration_interval_minutes),
            paused: false,
        });
        if hydration.next_at < now && !hydration.pending {
            hydration.next_at = now + Duration::minutes(settings.hydration_interval_minutes);
        }
        let mut s = Self {
            conn,
            settings,
            focus,
            focus_end_prompt: None,
            pending_focus_end_trigger: None,
            hydration,
            last_tick: now,
            last_date: now.date_naive(),
            presence_tracker: crate::presence::PresenceTracker::default(),
        };
        if previous_tick.date_naive() != now.date_naive() {
            s.rollover_focus(previous_tick)?;
        }
        s.materialize(now)?;
        s.persist()?;
        Ok(s)
    }
    fn load<T: serde::de::DeserializeOwned>(c: &Connection, key: &str) -> Result<Option<T>> {
        let raw: Option<String> = db(c
            .query_row("SELECT value FROM state WHERE key=?1", [key], |r| r.get(0))
            .optional())?;
        raw.map(|x| serde_json::from_str(&x).map_err(|e| format!("保存的 {key} 数据无法读取：{e}")))
            .transpose()
    }
    fn persist(&self) -> Result<()> {
        for (key, value) in [
            ("settings", serde_json::to_string(&self.settings)),
            ("focus", serde_json::to_string(&self.focus)),
            ("hydration", serde_json::to_string(&self.hydration)),
            ("last_tick", serde_json::to_string(&self.last_tick)),
        ] {
            // 2026-11-30：闲置桌宠不持续写入心跳，仅运行中的专注需要逐秒保存。
            if key == "last_tick" && !self.focus.as_ref().is_some_and(|f| f.phase == "running") {
                continue;
            }
            db(self.conn.execute("INSERT INTO state(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value WHERE state.value<>excluded.value",params![key,value.map_err(|e|e.to_string())?]))?;
        }
        Ok(())
    }
    fn rows<T, F: FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>>(
        &self,
        sql: &str,
        map: F,
    ) -> Result<Vec<T>> {
        let mut stmt = db(self.conn.prepare(sql))?;
        let rows = db(stmt.query_map([], map))?;
        db(rows.collect())
    }
    pub(crate) fn tasks(&self) -> Result<Vec<Task>> {
        // 2026-12-01：一次加载任务级扩展元数据（独立专注时长与提醒），合并到统一 Task 视图。
        let mut meta_stmt =
            db(self.conn.prepare("SELECT id, value FROM features WHERE kind='task_meta'"))?;
        let meta_rows = db(meta_stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        }))?;
        let mut meta_map = std::collections::HashMap::<String, TaskMeta>::new();
        for row in meta_rows {
            let (tid, raw) = db(row)?;
            if let Ok(m) = serde_json::from_str::<TaskMeta>(&raw) {
                meta_map.insert(tid, m);
            }
        }
        let mut list = self.rows("SELECT t.id,t.title,t.planned_date,t.important,t.note,t.repeat_rule,t.rule_id,t.completed_at,t.completed_date,t.archived,t.created_at,COALESCE((SELECT SUM(seconds) FROM sessions WHERE task_id=t.id AND kind='focus'),0) FROM tasks t ORDER BY t.important DESC,t.created_at DESC,t.id",|r|Ok(Task{id:r.get(0)?,title:r.get(1)?,planned_date:r.get(2)?,important:r.get(3)?,note:r.get(4)?,repeat_rule:r.get(5)?,rule_id:r.get(6)?,completed_at:r.get(7)?,completed_date:r.get(8)?,archived:r.get(9)?,created_at:r.get(10)?,focus_seconds:r.get(11)?,focus_minutes:None,break_minutes:None,focus_end_action:None,calendar:None,lunar_month:None,lunar_day:None,remind_days_before:None,remind_time:None}))?;
        for t in &mut list {
            if let Some(m) = meta_map.get(&t.id) {
                t.focus_minutes = m.focus_minutes;
                t.break_minutes = m.break_minutes;
                t.focus_end_action = m.focus_end_action.clone();
                t.calendar = m.calendar.clone();
                t.lunar_month = m.lunar_month;
                t.lunar_day = m.lunar_day;
                t.remind_days_before = m.remind_days_before;
                t.remind_time = m.remind_time.clone();
            }
        }
        Ok(list)
    }
    fn rules(&self) -> Result<Vec<Rule>> {
        self.rows(
            "SELECT id,title,note,important,repeat_rule,anchor_date,active FROM rules",
            |r| {
                Ok(Rule {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    note: r.get(2)?,
                    important: r.get(3)?,
                    repeat_rule: r.get(4)?,
                    anchor_date: r.get(5)?,
                    active: r.get(6)?,
                })
            },
        )
    }
    fn materialize(&mut self, now: DateTime<Local>) -> Result<()> {
        crate::routines::materialize(&self.conn, now)
    }
    pub fn snapshot(&mut self, now: DateTime<Local>) -> Result<Snapshot> {
        if now.date_naive() != self.last_date {
            self.materialize(now)?;
            self.last_date = now.date_naive();
        }
        let today = now.date_naive();
        let date = today.to_string();
        let week_start = today - Duration::days(today.weekday().num_days_from_monday() as i64);
        let week_end = week_start + Duration::days(6);
        let routine_snapshot = crate::routines::snapshot(&self.conn, now)?;
        let all_tasks = self.tasks()?;
        let archived_tasks = all_tasks.iter().filter(|t| t.archived).cloned().collect();
        let mut tasks: Vec<Task> = all_tasks.into_iter().filter(|t| !t.archived).collect();
        let mut views = Views::default();
        if let Some(f) = &self.focus {
            if f.kind == "focus" && !f.recorded {
                if let Some(t) = tasks.iter_mut().find(|t| Some(&t.id) == f.task_id.as_ref()) {
                    t.focus_seconds += f.elapsed_seconds - f.recorded_seconds;
                }
            }
        }
        for t in &mut tasks {
            if t.completed_at.is_some() {
                views.done.push(t.id.clone());
                continue;
            }
            if t.repeat_rule == "yearly" {
                if let Some(next) = next_task_occurrence(t, today) {
                    // 2026-12-02：每年节日/纪念日只归入「节日与纪念」（upcoming），不混入今天/本周普通待办，到设定时间按提醒规则弹出即可。
                    t.planned_date = Some(next.to_string());
                    views.upcoming.push(t.id.clone());
                }
                continue;
            }
            match &t.planned_date {
                None => views.inbox.push(t.id.clone()),
                Some(d) => {
                    let planned =
                        NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|e| e.to_string())?;
                    if planned <= today
                        && (t.rule_id.is_none() || planned == today)
                        && !t
                            .rule_id
                            .as_ref()
                            .map(|r| crate::routines::skipped(&self.conn, r, d))
                            .transpose()?
                            .unwrap_or(false)
                    {
                        views.today.push(t.id.clone());
                    }
                    if planned >= week_start && planned <= week_end {
                        views.week.push(t.id.clone());
                    }
                    // 2026-12-01：本周之后的普通任务统一归入待安排，待进入对应周/当天后自动流转到本周与今天；upcoming 仅保留节日与纪念日。
                    if planned > week_end {
                        views.inbox.push(t.id.clone());
                    }
                }
            }
        }
        let map: std::collections::HashMap<&str, &Task> =
            tasks.iter().map(|t| (t.id.as_str(), t)).collect();
        let next_date_key = |t: &Task| -> Option<NaiveDate> { next_task_occurrence(t, today) };
        views.inbox.sort_by(|a, b| {
            let ta = map[a.as_str()];
            let tb = map[b.as_str()];
            ta.planned_date
                .is_some()
                .cmp(&tb.planned_date.is_some())
                .then(ta.planned_date.cmp(&tb.planned_date))
                .then(tb.important.cmp(&ta.important))
        });
        views.today.sort_by(|a, b| {
            let a = map[a.as_str()];
            let b = map[b.as_str()];
            let time = |t: &Task| {
                routine_snapshot
                    .days
                    .iter()
                    .find(|d| d.task_id.as_deref() == Some(&t.id))
                    .map(|d| d.time.as_str())
                    .unwrap_or("")
            };
            a.rule_id
                .is_none()
                .cmp(&b.rule_id.is_none())
                .then(time(a).cmp(time(b)))
                .then(b.important.cmp(&a.important))
        });
        views.week.sort_by(|a, b| next_date_key(map[a.as_str()]).cmp(&next_date_key(map[b.as_str()])));
        views.upcoming.sort_by(|a, b| {
            next_date_key(map[a.as_str()])
                .cmp(&next_date_key(map[b.as_str()]))
                .then(map[b.as_str()].important.cmp(&map[a.as_str()].important))
        });
        views.done.sort_by(|a, b| {
            map[b.as_str()]
                .completed_at
                .cmp(&map[a.as_str()].completed_at)
        });
        let completed_tasks = db(self.conn.query_row(
            "SELECT COUNT(*) FROM tasks WHERE completed_date=?1 AND archived=0",
            [&date],
            |r| r.get(0),
        ))?;
        let mut focus_seconds: i64 = db(self.conn.query_row(
            "SELECT COALESCE(SUM(seconds),0) FROM sessions WHERE recorded_date=?1 AND kind='focus'",
            [&date],
            |r| r.get(0),
        ))?;
        if let Some(f) = &self.focus {
            if f.kind == "focus" && !f.recorded {
                focus_seconds += f.elapsed_seconds - f.recorded_seconds;
            }
        }
        let water_count = db(self.conn.query_row(
            "SELECT COUNT(*) FROM drinks WHERE recorded_date=?1",
            [&date],
            |r| r.get(0),
        ))?;
        let daily_note = db(self
            .conn
            .query_row("SELECT text FROM notes WHERE date=?1", [&date], |r| {
                r.get(0)
            })
            .optional())?
        .unwrap_or_default();
        let dnd_active = self.is_dnd_active(now);
        let presence_state = self.presence_tracker.state();
        let auto_dnd_reason = if self.settings.auto_meeting_dnd {
            presence_state.auto_dnd_reason
        } else {
            None
        };
        let auto_dnd_active = auto_dnd_reason.is_some();
        Ok(Snapshot {
            today: date,
            tasks,
            archived_tasks,
            views,
            settings: self.settings.clone(),
            focus: self.focus.clone(),
            focus_end_prompt: self.focus_end_prompt.clone(),
            hydration: self.hydration.clone(),
            stats: Stats {
                completed_tasks,
                focus_seconds,
                water_count,
            },
            daily_note,
            routines: routine_snapshot,
            vocabulary: crate::vocabulary::snapshot(&self.conn, now)?,
            reminder: if dnd_active || presence_state.away_active {
                None
            } else {
                self.reminder(now)?
            },
            dnd_active,
            auto_dnd_active,
            auto_dnd_reason,
            away_active: presence_state.away_active,
            system_sleepy: presence_state.system_sleepy,
        })
    }
    // 2026-12-07：判断手动免打扰是否生效（用于区分手动静音与自动会议静音）。
    pub fn is_manual_dnd_active(&self, now: DateTime<Local>) -> bool {
        match self.settings.dnd_mode.as_str() {
            "indefinite" => true,
            "1h" => self
                .settings
                .dnd_until
                .as_deref()
                .and_then(|raw| DateTime::parse_from_rfc3339(raw).ok())
                .is_some_and(|until| now < until.with_timezone(&Local)),
            _ => false,
        }
    }
    // 2026-12-07：判断自动会议/演示免打扰是否生效。
    pub fn is_auto_dnd_active(&self) -> bool {
        self.settings.auto_meeting_dnd && self.presence_tracker.state().auto_dnd_reason.is_some()
    }
    // 2026-12-03：单一免打扰判定入口；供前端快照、提醒抑制与系统通知共用（2026-12-07 合并自动会议免打扰）。
    pub fn is_dnd_active(&self, now: DateTime<Local>) -> bool {
        self.is_manual_dnd_active(now) || self.is_auto_dnd_active()
    }
    // 2026-12-07：接收系统无感传感采样并推进状态机：处理自动会议静音、离开顺延喝水与可选离开暂停专注。
    pub fn apply_presence(
        &mut self,
        probe: &crate::presence::SystemProbe,
        now: DateTime<Local>,
    ) -> Result<crate::presence::PresenceEvents> {
        let cfg = crate::presence::PresenceConfig {
            auto_meeting_dnd: self.settings.auto_meeting_dnd,
            idle_reset_enabled: self.settings.idle_reset_enabled,
            away_threshold_secs: (self.settings.idle_reset_minutes.max(1) as u64) * 60,
            sleepy_threshold_secs: 180,
            pause_focus_on_away: self.settings.pause_focus_on_away,
        };
        let events = self.presence_tracker.update(probe, &cfg, now);
        let state = self.presence_tracker.state();
        let mut mutated = false;

        if state.auto_dnd_reason.is_some() || state.away_active {
            if self.hydration.pending {
                self.hydration.pending = false;
                mutated = true;
            }
        }
        if events.returned_from_away_secs.is_some() {
            // 2026-12-07：离开达到阈值后回到工位，视作已自然休息，温柔顺延下一次喝水提醒并清掉过期锁屏倒数。
            self.hydration.pending = false;
            self.hydration.next_at =
                now + Duration::minutes(self.settings.hydration_interval_minutes);
            self.focus_end_prompt = None;
            mutated = true;
        }
        if events.should_pause_focus {
            if let Some(f) = self.focus.as_mut() {
                if f.kind == "focus" && f.phase == "running" {
                    f.phase = "paused".into();
                    f.interrupted = true;
                    mutated = true;
                }
            }
        }
        if mutated {
            self.persist()?;
        }
        Ok(events)
    }
    pub fn take_focus_end_trigger(&mut self) -> Option<String> {
        self.pending_focus_end_trigger.take()
    }
    fn in_water_hours(&self, now: DateTime<Local>) -> bool {
        let s = &self.settings;
        if s.weekdays_only && matches!(now.weekday(), Weekday::Sat | Weekday::Sun) {
            return false;
        }
        let minute = now.hour() * 60 + now.minute();
        let parse = |v: &str| {
            NaiveTime::parse_from_str(v, "%H:%M")
                .map(|t| t.hour() * 60 + t.minute())
                .unwrap_or(0)
        };
        minute >= parse(&s.hydration_start) && minute < parse(&s.hydration_end)
    }
    fn record_focus(&mut self, now: DateTime<Local>) -> Result<()> {
        if let Some(f) = self.focus.as_mut() {
            if !f.recorded {
                let seconds = f.elapsed_seconds - f.recorded_seconds;
                if seconds > 0 {
                    db(self.conn.execute("INSERT INTO sessions(id,task_id,kind,seconds,recorded_date,ended_at) VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(id) DO UPDATE SET seconds=MAX(sessions.seconds,excluded.seconds),ended_at=excluded.ended_at",params![f.id,f.task_id,f.kind,seconds,now.date_naive().to_string(),now.to_rfc3339()]))?;
                }
                f.recorded = true;
                f.recorded_seconds = f.elapsed_seconds;
            }
        }
        Ok(())
    }
    pub fn tick(&mut self, now: DateTime<Local>) -> Result<TickEvents> {
        let previous = self.last_tick;
        let delta_millis = (now - previous).num_milliseconds();
        if delta_millis <= 0 {
            return Ok(TickEvents::default());
        }
        let delta = delta_millis / 1000;
        self.last_tick = now;
        // 2026-11-30：跨日时先封存前一天的专注段，累计时长仍连续显示。
        if now.date_naive() != previous.date_naive() {
            self.rollover_focus(previous)?;
        }
        if now.date_naive() != self.last_date {
            self.materialize(now)?;
            self.last_date = now.date_naive();
        }
        let mut events = TickEvents::default();
        let mut finished_focus: Option<(String, Option<String>, Option<i64>)> = None;
        if let Some(f) = self.focus.as_mut() {
            if f.phase == "running" {
                if delta_millis > 5000 {
                    f.phase = "paused".into();
                    f.interrupted = true;
                } else {
                    // 2026-11-30：累计毫秒余量，避免频繁操作和调度误差让计时变慢。
                    let millis = f.remainder_millis + delta_millis;
                    f.elapsed_seconds = (f.elapsed_seconds + millis / 1000).min(f.planned_seconds);
                    f.remainder_millis = millis % 1000;
                    if f.elapsed_seconds >= f.planned_seconds {
                        f.phase = "finished".into();
                        events.focus_finished = true;
                        if f.kind == "break" {
                            events.break_finished = true;
                        } else {
                            finished_focus =
                                Some((f.title.clone(), f.end_action.clone(), f.break_minutes));
                        }
                    }
                }
            }
        }
        if events.focus_finished {
            self.record_focus(now)?;
            // 2026-12-01：专注自然结束且任务或全局开启了强制休息/锁屏时，先给 10 秒倒数预告供延后或跳过。
            // 2026-12-07：若当前处于会议/投屏免打扰期，不触发强制全屏遮罩或锁屏，避免演示中断。
            if let Some((task_title, task_action, task_break)) = finished_focus {
                let effective_mode = task_action.unwrap_or_else(|| self.settings.focus_end_action.clone());
                if effective_mode != "none" && !self.is_dnd_active(now) {
                    self.focus_end_prompt = Some(FocusEndPrompt {
                        mode: effective_mode,
                        remaining_seconds: 10,
                        task_title,
                        remainder_millis: 0,
                        break_minutes: task_break,
                    });
                }
            }
        } else if self.focus_end_prompt.is_some() {
            // 2026-12-01：预告倒数同样累计毫秒余量，避免 999ms 调度误差或中途操作卡住倒计时；若休眠超时则自动取消。
            if delta_millis > 15_000 {
                self.focus_end_prompt = None;
            } else {
                let mut trigger: Option<(String, Option<i64>)> = None;
                if let Some(prompt) = self.focus_end_prompt.as_mut() {
                    let millis = prompt.remainder_millis + delta_millis;
                    let step = millis / 1000;
                    prompt.remainder_millis = millis % 1000;
                    if step > 0 {
                        prompt.remaining_seconds -= step;
                        if prompt.remaining_seconds <= 0 {
                            trigger = Some((prompt.mode.clone(), prompt.break_minutes));
                        }
                    }
                }
                if let Some((mode, break_override)) = trigger {
                    self.focus_end_prompt = None;
                    if mode == "overlay" {
                        self.begin_break(break_override, now)?;
                        events.open_break_overlay = true;
                    } else if mode == "lock_screen" {
                        events.lock_screen = true;
                    }
                }
            }
        }
        // 2026-12-03：1 小时免打扰到期后自动复位，避免用户忘记恢复提醒。
        if self.settings.dnd_mode == "1h" && !self.is_manual_dnd_active(now) {
            self.settings.dnd_mode = "off".into();
            self.settings.dnd_until = None;
        }
        let dnd_active = self.is_dnd_active(now);
        let away_active = self.presence_tracker.state().away_active;
        let deferred = self.settings.defer_during_focus
            && self
                .focus
                .as_ref()
                .is_some_and(|f| f.kind == "focus" && f.phase != "finished");
        if dnd_active || away_active || !self.settings.hydration_enabled || !self.in_water_hours(now) {
            self.hydration.pending = false;
            if self.settings.hydration_enabled && self.hydration.next_at <= now {
                self.hydration.next_at =
                    now + Duration::minutes(self.settings.hydration_interval_minutes);
            }
        } else if self.settings.hydration_enabled
            && !self.hydration.paused
            && !self.hydration.pending
            && !deferred
            && now >= self.hydration.next_at
        {
            if delta > 120 {
                self.hydration.next_at =
                    now + Duration::minutes(self.settings.hydration_interval_minutes);
            } else {
                self.hydration.pending = true;
                events.water_due = true;
            }
        }
        self.persist()?;
        Ok(events)
    }
    fn rollover_focus(&mut self, previous: DateTime<Local>) -> Result<()> {
        self.record_focus(previous)?;
        if let Some(f) = self.focus.as_mut() {
            if f.phase != "finished" {
                f.id = id();
                f.recorded = false;
            }
        }
        Ok(())
    }
    fn find_task(&self, task_id: &str) -> Result<Task> {
        self.tasks()?
            .into_iter()
            .find(|t| t.id == task_id && !t.archived)
            .ok_or("任务已不存在，请刷新后重试".into())
    }
    fn complete(&self, task_id: &str, now: DateTime<Local>) -> Result<()> {
        if let Ok(task) = self.find_task(task_id) {
            // 2026-12-01：每年纪念日（阳历/阴历）勾选完成后自动顺延至下一年对应公历日期，保持次年持续提醒。
            if task.repeat_rule == "yearly" {
                let today = now.date_naive();
                let next_year = if task.calendar.as_deref() == Some("lunar") {
                    task.lunar_month.zip(task.lunar_day).and_then(|(m, d)| {
                        let current = next_task_occurrence(&task, today).unwrap_or(today);
                        crate::lunar::next_lunar_occurrence(m, d, current + Duration::days(1))
                    })
                } else {
                    task.planned_date.as_deref().and_then(|d| {
                        let anchor = NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()?;
                        let current = next_yearly_occurrence(anchor, today);
                        Some(yearly_date_for_year(anchor, current.year() + 1))
                    })
                };
                if let Some(next_date) = next_year {
                    db(self.conn.execute(
                        "UPDATE tasks SET planned_date=?1, completed_at=NULL, completed_date=NULL WHERE id=?2",
                        params![next_date.to_string(), task_id],
                    ))?;
                    return Ok(());
                }
            }
        }
        db(self.conn.execute(
            "UPDATE tasks SET completed_at=?1,completed_date=?2 WHERE id=?3",
            params![now.to_rfc3339(), now.date_naive().to_string(), task_id],
        ))?;
        Ok(())
    }
    // 2026-12-01：统一休息启动入口，支持任务独立休息时长覆盖全局默认休息时长。
    fn begin_break(&mut self, break_override: Option<i64>, now: DateTime<Local>) -> Result<()> {
        if self.focus.as_ref().is_some_and(|f| f.phase != "finished") {
            return Err("已有一段专注或休息，请先结束它".into());
        }
        let break_title = if self.settings.language == "en" {
            "Take a quick break"
        } else {
            "休息一下，伸个懒腰"
        };
        self.focus = Some(Focus {
            id: id(),
            task_id: None,
            title: break_title.into(),
            kind: "break".into(),
            phase: "running".into(),
            planned_seconds: 60 * break_override.unwrap_or(self.settings.break_minutes),
            elapsed_seconds: 0,
            interrupted: false,
            recorded: false,
            recorded_seconds: 0,
            remainder_millis: 0,
            end_action: None,
            break_minutes: None,
        });
        self.last_tick = now;
        Ok(())
    }
    fn begin(&mut self, task: Option<Task>, kind: &str, now: DateTime<Local>) -> Result<()> {
        if kind == "break" {
            return self.begin_break(task.as_ref().and_then(|t| t.break_minutes), now);
        }
        if self.focus.as_ref().is_some_and(|f| f.phase != "finished") {
            return Err("已有一段专注或休息，请先结束它".into());
        }
        // 2026-12-01：专注时长、休息时长与结束动作均按「任务单独设置 > 固定计划 > 全局默认设置」生效。
        let task_minutes = task.as_ref().and_then(|t| t.focus_minutes);
        let task_break_minutes = task.as_ref().and_then(|t| t.break_minutes);
        let task_end_action = task.as_ref().and_then(|t| t.focus_end_action.clone());
        let routine_minutes = task
            .as_ref()
            .and_then(|t| t.rule_id.as_ref().zip(t.planned_date.as_ref()))
            .map(|(r, d)| crate::routines::minutes(&self.conn, r, d))
            .transpose()?
            .flatten();
        self.focus = Some(Focus {
            id: id(),
            task_id: task.as_ref().map(|t| t.id.clone()),
            title: task.map(|t| t.title).unwrap_or_else(|| "快速专注".into()),
            kind: kind.into(),
            phase: "running".into(),
            planned_seconds: 60
                * task_minutes
                    .or(routine_minutes)
                    .unwrap_or(self.settings.focus_minutes),
            elapsed_seconds: 0,
            interrupted: false,
            recorded: false,
            recorded_seconds: 0,
            remainder_millis: 0,
            end_action: task_end_action,
            break_minutes: task_break_minutes,
        });
        if self.settings.defer_during_focus {
            self.hydration.pending = false;
        }
        self.last_tick = now;
        Ok(())
    }
    pub fn dispatch(&mut self, action: Action, now: DateTime<Local>) -> Result<()> {
        if !matches!(
            action,
            Action::DismissFocusEndPrompt | Action::TriggerFocusEndNow | Action::ExtendFocus { .. }
        ) {
            // 2026-12-01：若派发用户动作时恰逢倒数归零，需透传锁屏/遮罩触发信号避免漏触发。
            let tick_events = self.tick(now)?;
            if tick_events.lock_screen {
                self.pending_focus_end_trigger = Some("lock_screen".into());
            } else if tick_events.open_break_overlay {
                self.pending_focus_end_trigger = Some("overlay".into());
            }
        }
        let previous = (
            self.settings.clone(),
            self.focus.clone(),
            self.hydration.clone(),
            self.focus_end_prompt.clone(),
        );
        db(self.conn.execute_batch("SAVEPOINT user_action"))?;
        let result = (|| -> Result<()> {
            match action {
                Action::SaveRoutine { id, draft } => self.save_routine(id, draft, now)?,
                Action::RoutineDay {
                    id,
                    date,
                    status,
                    time,
                } => self.routine_day(id, date, status, time, now)?,
                Action::SaveWord { id, draft } => self.save_word(id, draft, now)?,
                Action::ImportWords { text } => self.import_words(text, now)?,
                Action::ArchiveWord { id, archived } => self.archive_word(id, archived)?,
                Action::ReviewWord { id, grade } => self.review_word(id, grade, now)?,
                Action::SaveReviewPreferences { preferences } => {
                    preferences.validate()?;
                    crate::features::put(&self.conn, "vocab_prefs", "settings", &preferences)?;
                }
                Action::DismissReminder { snooze } => self.dismiss_reminder(snooze, now)?,
                Action::CreateTask { draft } => {
                    draft.validate()?;
                    let resolved_date = draft.resolved_planned_date(now.date_naive())?;
                    let rule_id = if matches!(
                        draft.repeat_rule.as_str(),
                        "daily" | "weekdays" | "weekly"
                    ) {
                        let rid = id();
                        db(self.conn.execute("INSERT INTO rules(id,title,note,important,repeat_rule,anchor_date) VALUES(?1,?2,?3,?4,?5,?6)",params![rid,draft.title.trim(),draft.note,draft.important,draft.repeat_rule,resolved_date]))?;
                        Some(rid)
                    } else {
                        None
                    };
                    let tid = id();
                    db(self.conn.execute("INSERT INTO tasks(id,title,planned_date,important,note,repeat_rule,rule_id,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![tid,draft.title.trim(),resolved_date,draft.important,draft.note,draft.repeat_rule,rule_id,now.to_rfc3339()]))?;
                    let meta = draft.meta();
                    if !meta.is_empty() {
                        crate::features::put(&self.conn, "task_meta", &tid, &meta)?;
                    }
                }
                Action::UpdateTask { id: tid, draft } => {
                    draft.validate()?;
                    let resolved_date = draft.resolved_planned_date(now.date_naive())?;
                    let old = self.find_task(&tid)?;
                    // 2026-11-30：编辑重复规则时同步模板，历史完成实例保持原样；每年纪念日独立维护不写入周循环模板。
                    let rid = if !matches!(
                        draft.repeat_rule.as_str(),
                        "daily" | "weekdays" | "weekly"
                    ) {
                        if let Some(r) = old.rule_id {
                            db(self
                                .conn
                                .execute("UPDATE rules SET active=0 WHERE id=?1", [r]))?;
                        }
                        None
                    } else {
                        let r = old.rule_id.unwrap_or_else(id);
                        db(self.conn.execute("INSERT INTO rules(id,title,note,important,repeat_rule,anchor_date) VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(id) DO UPDATE SET title=excluded.title,note=excluded.note,important=excluded.important,repeat_rule=excluded.repeat_rule,anchor_date=excluded.anchor_date,active=1",params![r,draft.title.trim(),draft.note,draft.important,draft.repeat_rule,resolved_date]))?;
                        Some(r)
                    };
                    db(self.conn.execute("UPDATE tasks SET title=?1,planned_date=?2,important=?3,note=?4,repeat_rule=?5,rule_id=?6 WHERE id=?7",params![draft.title.trim(),resolved_date,draft.important,draft.note,draft.repeat_rule,rid,tid]))?;
                    let meta = draft.meta();
                    if !meta.is_empty()
                        || crate::features::get::<TaskMeta>(&self.conn, "task_meta", &tid)?
                            .is_some()
                    {
                        crate::features::put(&self.conn, "task_meta", &tid, &meta)?;
                    }
                    // 2026-12-02：专注进行中修改该任务的标题、休息时长或专注结束动作时，同步更新当前活跃专注配置，避免沿用旧设置漏触发遮罩。
                    if let Some(f) = self.focus.as_mut() {
                        if f.task_id.as_deref() == Some(tid.as_str())
                            && f.kind == "focus"
                            && f.phase != "finished"
                        {
                            f.title = draft.title.trim().into();
                            f.end_action = meta.focus_end_action.clone();
                            f.break_minutes = meta.break_minutes;
                        }
                    }
                }
                Action::ToggleTask { id } => {
                    let task = self.find_task(&id)?;
                    if task.completed_at.is_some() {
                        db(self.conn.execute(
                            "UPDATE tasks SET completed_at=NULL,completed_date=NULL WHERE id=?1",
                            [id],
                        ))?;
                    } else {
                        if self
                            .focus
                            .as_ref()
                            .is_some_and(|f| f.task_id.as_deref() == Some(id.as_str()))
                        {
                            self.record_focus(now)?;
                            self.focus = None;
                        }
                        self.complete(&id, now)?;
                    }
                }
                Action::ArchiveTask { id } => {
                    let task = self.find_task(&id)?;
                    if self
                        .focus
                        .as_ref()
                        .is_some_and(|f| f.task_id.as_deref() == Some(&id) && f.phase != "finished")
                    {
                        return Err("请先结束该任务的专注，再归档".into());
                    }
                    db(self
                        .conn
                        .execute("UPDATE tasks SET archived=1 WHERE id=?1", [id]))?;
                    if let Some(r) = task.rule_id {
                        db(self
                            .conn
                            .execute("UPDATE rules SET active=0 WHERE id=?1", [r]))?;
                    }
                }
                Action::RestoreTask { id } => {
                    let task = self
                        .tasks()?
                        .into_iter()
                        .find(|t| t.id == id && t.archived)
                        .ok_or("未找到已归档任务")?;
                    db(self
                        .conn
                        .execute("UPDATE tasks SET archived=0 WHERE id=?1", [id]))?;
                    if let Some(r) = task.rule_id {
                        db(self
                            .conn
                            .execute("UPDATE rules SET active=1 WHERE id=?1", [r]))?;
                    }
                }
                Action::MoveOverdue => {
                    db(self.conn.execute("UPDATE tasks SET planned_date=?1 WHERE planned_date<?1 AND completed_at IS NULL AND archived=0 AND rule_id IS NULL",[now.date_naive().to_string()]))?;
                }
                Action::StartFocus { task_id } => {
                    let t = self.find_task(&task_id)?;
                    if t.completed_at.is_some() {
                        return Err("已完成任务请先撤销完成，再开始专注".into());
                    }
                    self.focus_end_prompt = None;
                    self.begin(Some(t), "focus", now)?;
                }
                // 2026-12-03：无任务一键快速专注，遵循统一专注状态机、延后与结束保护逻辑。
                Action::StartQuickFocus { minutes, title } => {
                    if self.focus.as_ref().is_some_and(|f| f.phase != "finished") {
                        return Err("已有一段专注或休息，请先结束它".into());
                    }
                    let mins = minutes.unwrap_or(self.settings.focus_minutes);
                    if !(1..=240).contains(&mins) {
                        return Err("专注时长需为 1–240 分钟".into());
                    }
                    let default_quick_title = if self.settings.language == "en" {
                        "Quick Focus"
                    } else {
                        "快速专注"
                    };
                    let focus_title = title
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or(default_quick_title)
                        .chars()
                        .take(200)
                        .collect::<String>();
                    self.focus_end_prompt = None;
                    self.focus = Some(Focus {
                        id: id(),
                        task_id: None,
                        title: focus_title,
                        kind: "focus".into(),
                        phase: "running".into(),
                        planned_seconds: 60 * mins,
                        elapsed_seconds: 0,
                        interrupted: false,
                        recorded: false,
                        recorded_seconds: 0,
                        remainder_millis: 0,
                        end_action: None,
                        break_minutes: None,
                    });
                    if self.settings.defer_during_focus {
                        self.hydration.pending = false;
                    }
                    self.last_tick = now;
                }
                Action::PauseFocus => {
                    if let Some(f) = self.focus.as_mut() {
                        if f.phase == "running" {
                            f.phase = "paused".into();
                        }
                    }
                }
                Action::ResumeFocus => {
                    if let Some(f) = self.focus.as_mut() {
                        if f.phase == "paused" {
                            f.phase = "running".into();
                            f.interrupted = false;
                            self.last_tick = now;
                        }
                    }
                }
                Action::StopFocus => {
                    self.record_focus(now)?;
                    self.focus = None;
                    self.focus_end_prompt = None;
                }
                Action::CompleteFocusedTask => {
                    let f = self.focus.clone().ok_or("当前没有专注任务")?;
                    if f.kind != "focus" || f.phase != "finished" {
                        return Err("请在专注结束后确认完成任务".into());
                    }
                    self.record_focus(now)?;
                    if let Some(t) = f.task_id {
                        self.complete(&t, now)?;
                    }
                    self.focus = None;
                    self.focus_end_prompt = None;
                }
                Action::ContinueFocus => {
                    let f = self.focus.clone().ok_or("当前没有专注任务")?;
                    if f.phase != "finished" {
                        return Err("请先结束当前计时".into());
                    }
                    if f.kind != "focus" {
                        return Err("休息已结束，请从待办选择下一件事".into());
                    }
                    let task = f.task_id.as_ref().map(|t| self.find_task(t)).transpose()?;
                    self.focus_end_prompt = None;
                    if task.is_some() {
                        self.begin(task, "focus", now)?;
                    } else {
                        // 2026-12-03：无任务快速专注续接时保留原标题与原计划分钟数。
                        let mins = (f.planned_seconds / 60).clamp(1, 240);
                        self.focus = Some(Focus {
                            id: id(),
                            task_id: None,
                            title: f.title,
                            kind: "focus".into(),
                            phase: "running".into(),
                            planned_seconds: mins * 60,
                            elapsed_seconds: 0,
                            interrupted: false,
                            recorded: false,
                            recorded_seconds: 0,
                            remainder_millis: 0,
                            end_action: f.end_action,
                            break_minutes: f.break_minutes,
                        });
                        if self.settings.defer_during_focus {
                            self.hydration.pending = false;
                        }
                        self.last_tick = now;
                    }
                }
                Action::StartBreak => {
                    if self.focus.as_ref().is_some_and(|f| f.phase != "finished") {
                        return Err("请先结束当前专注".into());
                    }
                    let break_override = self.focus.as_ref().and_then(|f| f.break_minutes);
                    self.focus_end_prompt = None;
                    self.begin_break(break_override, now)?;
                }
                // 2026-12-01：专注结束后延后指定分钟，先封存原段再新开一段专注计时。
                Action::ExtendFocus { minutes } => {
                    if !(1..=60).contains(&minutes) {
                        return Err("延后时长需为 1–60 分钟".into());
                    }
                    let f = self.focus.clone().ok_or("当前没有专注任务")?;
                    if f.kind != "focus" {
                        return Err("仅专注阶段支持延后".into());
                    }
                    self.record_focus(now)?;
                    self.focus_end_prompt = None;
                    self.focus = Some(Focus {
                        id: id(),
                        task_id: f.task_id,
                        title: f.title,
                        kind: "focus".into(),
                        phase: "running".into(),
                        planned_seconds: minutes * 60,
                        elapsed_seconds: 0,
                        interrupted: false,
                        recorded: false,
                        recorded_seconds: 0,
                        remainder_millis: 0,
                        end_action: f.end_action,
                        break_minutes: f.break_minutes,
                    });
                    if self.settings.defer_during_focus {
                        self.hydration.pending = false;
                    }
                    self.last_tick = now;
                }
                Action::DismissFocusEndPrompt => {
                    self.focus_end_prompt = None;
                }
                Action::TriggerFocusEndNow => {
                    if let Some(prompt) = self.focus_end_prompt.take() {
                        if prompt.mode == "overlay" {
                            self.begin_break(prompt.break_minutes, now)?;
                            self.pending_focus_end_trigger = Some("overlay".into());
                        } else if prompt.mode == "lock_screen" {
                            self.pending_focus_end_trigger = Some("lock_screen".into());
                        }
                    }
                }
                Action::ConfirmDrink => {
                    if self.hydration.pending {
                        db(self.conn.execute(
                            "INSERT INTO drinks(id,recorded_date,recorded_at) VALUES(?1,?2,?3)",
                            params![id(), now.date_naive().to_string(), now.to_rfc3339()],
                        ))?;
                    }
                    self.hydration.pending = false;
                    self.hydration.next_at =
                        now + Duration::minutes(self.settings.hydration_interval_minutes);
                }
                Action::SnoozeDrink => {
                    self.hydration.pending = false;
                    self.hydration.next_at = now + Duration::minutes(10);
                }
                Action::PauseReminders { paused } => {
                    self.hydration.paused = paused;
                    self.hydration.pending = false;
                    self.hydration.next_at =
                        now + Duration::minutes(self.settings.hydration_interval_minutes);
                }
                // 2026-12-03：会议/投屏免打扰统一控制入口，开启时立即收敛待确认喝水提示。
                Action::SetDnd { mode } => match mode.as_str() {
                    "off" => {
                        self.settings.dnd_mode = "off".into();
                        self.settings.dnd_until = None;
                    }
                    "1h" => {
                        self.settings.dnd_mode = "1h".into();
                        self.settings.dnd_until = Some((now + Duration::hours(1)).to_rfc3339());
                        self.hydration.pending = false;
                    }
                    "indefinite" => {
                        self.settings.dnd_mode = "indefinite".into();
                        self.settings.dnd_until = None;
                        self.hydration.pending = false;
                    }
                    _ => return Err("请选择有效的免打扰模式".into()),
                },
                Action::SaveSettings { settings } => {
                    settings.validate()?;
                    if settings.hydration_enabled != self.settings.hydration_enabled
                        || settings.hydration_interval_minutes
                            != self.settings.hydration_interval_minutes
                        || settings.hydration_start != self.settings.hydration_start
                        || settings.hydration_end != self.settings.hydration_end
                        || settings.weekdays_only != self.settings.weekdays_only
                    {
                        self.hydration.pending = false;
                        self.hydration.next_at =
                            now + Duration::minutes(settings.hydration_interval_minutes);
                    }
                    self.settings = settings;
                }
                Action::SaveNote { text } => {
                    if text.chars().count() > 5000 {
                        return Err("今日小记最多 5000 个字".into());
                    }
                    db(self.conn.execute("INSERT INTO notes(date,text) VALUES(?1,?2) ON CONFLICT(date) DO UPDATE SET text=excluded.text",params![now.date_naive().to_string(),text]))?;
                }
            }
            self.persist()
        })();
        match result {
            Ok(()) => db(self.conn.execute_batch("RELEASE user_action")),
            Err(e) => {
                db(self
                    .conn
                    .execute_batch("ROLLBACK TO user_action; RELEASE user_action"))?;
                self.settings = previous.0;
                self.focus = previous.1;
                self.hydration = previous.2;
                self.focus_end_prompt = previous.3;
                Err(e)
            }
        }
    }
    pub fn export_backup(&self) -> Result<String> {
        let rules = self.rules()?;
        let mut sessions = self.rows(
            "SELECT id,task_id,kind,seconds,recorded_date,ended_at FROM sessions",
            |r| {
                Ok(Session {
                    id: r.get(0)?,
                    task_id: r.get(1)?,
                    kind: r.get(2)?,
                    seconds: r.get(3)?,
                    recorded_date: r.get(4)?,
                    ended_at: r.get(5)?,
                })
            },
        )?;
        if let Some(f) = &self.focus {
            if !f.recorded && f.elapsed_seconds > f.recorded_seconds {
                sessions.push(Session {
                    id: f.id.clone(),
                    task_id: f.task_id.clone(),
                    kind: f.kind.clone(),
                    seconds: f.elapsed_seconds - f.recorded_seconds,
                    recorded_date: self.last_tick.date_naive().to_string(),
                    ended_at: self.last_tick.to_rfc3339(),
                });
            }
        }
        let drinks = self.rows("SELECT id,recorded_date,recorded_at FROM drinks", |r| {
            Ok(Drink {
                id: r.get(0)?,
                recorded_date: r.get(1)?,
                recorded_at: r.get(2)?,
            })
        })?;
        let notes = self.rows("SELECT date,text FROM notes", |r| {
            Ok(Note {
                date: r.get(0)?,
                text: r.get(1)?,
            })
        })?;
        serde_json::to_string_pretty(&Backup {
            version: 2,
            features: crate::features::export(&self.conn)?,
            tasks: self.tasks()?,
            rules,
            sessions,
            drinks,
            notes,
            settings: self.settings.clone(),
        })
        .map_err(|e| e.to_string())
    }
    pub fn import_backup(&mut self, text: &str, now: DateTime<Local>) -> Result<()> {
        let b: Backup = serde_json::from_str(text).map_err(|_| "这不是有效的 Lamby 备份文件")?;
        if b.version != 1 && b.version != 2 {
            return Err("备份版本不兼容".into());
        }
        b.settings.validate()?;
        for record in &b.features {
            crate::features::validate(record)?;
        }
        for t in &b.tasks {
            TaskDraft {
                title: t.title.clone(),
                planned_date: t.planned_date.clone(),
                important: t.important,
                note: t.note.clone(),
                repeat_rule: t.repeat_rule.clone(),
                focus_minutes: t.focus_minutes,
                break_minutes: t.break_minutes,
                focus_end_action: t.focus_end_action.clone(),
                calendar: t.calendar.clone(),
                lunar_month: t.lunar_month,
                lunar_day: t.lunar_day,
                remind_days_before: t.remind_days_before,
                remind_time: t.remind_time.clone(),
            }
            .validate()?;
            if DateTime::parse_from_rfc3339(&t.created_at).is_err()
                || t.completed_at
                    .as_ref()
                    .is_some_and(|value| DateTime::parse_from_rfc3339(value).is_err())
                || t.completed_date
                    .as_ref()
                    .is_some_and(|value| NaiveDate::parse_from_str(value, "%Y-%m-%d").is_err())
                || t.completed_at.is_some() != t.completed_date.is_some()
            {
                return Err("备份中的任务记录日期无效".into());
            }
        }
        for r in &b.rules {
            TaskDraft {
                title: r.title.clone(),
                planned_date: Some(r.anchor_date.clone()),
                important: r.important,
                note: r.note.clone(),
                repeat_rule: r.repeat_rule.clone(),
                focus_minutes: None,
                break_minutes: None,
                focus_end_action: None,
                calendar: None,
                lunar_month: None,
                lunar_day: None,
                remind_days_before: None,
                remind_time: None,
            }
            .validate()?;
        }
        for s in &b.sessions {
            if s.seconds < 0
                || !["focus", "break"].contains(&s.kind.as_str())
                || NaiveDate::parse_from_str(&s.recorded_date, "%Y-%m-%d").is_err()
            {
                return Err("备份中的专注记录无效".into());
            }
        }
        for d in &b.drinks {
            if NaiveDate::parse_from_str(&d.recorded_date, "%Y-%m-%d").is_err()
                || DateTime::parse_from_rfc3339(&d.recorded_at).is_err()
            {
                return Err("备份中的喝水记录日期无效".into());
            }
        }
        // 2026-11-30：导入采用合并策略，不覆盖当前任务、设置和同日小记；整个导入原子提交。
        let tx = db(self.conn.transaction())?;
        for r in b.rules {
            db(tx.execute("INSERT OR IGNORE INTO rules(id,title,note,important,repeat_rule,anchor_date,active) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![r.id,r.title,r.note,r.important,r.repeat_rule,r.anchor_date,r.active]))?;
        }
        for t in b.tasks {
            db(tx.execute("INSERT OR IGNORE INTO tasks(id,title,planned_date,important,note,repeat_rule,rule_id,completed_at,completed_date,archived,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",params![t.id,t.title,t.planned_date,t.important,t.note,t.repeat_rule,t.rule_id,t.completed_at,t.completed_date,t.archived,t.created_at]))?;
        }
        for s in b.sessions {
            db(tx.execute("INSERT INTO sessions(id,task_id,kind,seconds,recorded_date,ended_at) VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(id) DO UPDATE SET seconds=MAX(sessions.seconds,excluded.seconds),ended_at=excluded.ended_at",params![s.id,s.task_id,s.kind,s.seconds,s.recorded_date,s.ended_at]))?;
        }
        for d in b.drinks {
            db(tx.execute(
                "INSERT OR IGNORE INTO drinks(id,recorded_date,recorded_at) VALUES(?1,?2,?3)",
                params![d.id, d.recorded_date, d.recorded_at],
            ))?;
        }
        for n in b.notes {
            NaiveDate::parse_from_str(&n.date, "%Y-%m-%d").map_err(|_| "备份中的小记日期无效")?;
            db(tx.execute(
                "INSERT OR IGNORE INTO notes(date,text) VALUES(?1,?2)",
                params![n.date, n.text],
            ))?;
        }
        crate::features::import(&tx, &b.features)?;
        db(tx.commit())?;
        self.materialize(now)?;
        Ok(())
    }
}
