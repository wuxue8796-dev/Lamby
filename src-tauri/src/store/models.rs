// 2026-12-14：从 store.rs 拆出核心数据协议、校验与日期计算模型；新增护眼提醒、7 天统计与高频轻量 TickState。
use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};

pub type Result<T> = std::result::Result<T, String>;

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

fn default_eye_care_interval() -> i64 {
    20
}

// 2026-12-14：校验皮肤标识，保留内置 pixel / bongo，同时允许 local custom:<slug> 自定义皮肤包。
pub fn is_valid_skin_id(skin: &str) -> bool {
    if matches!(skin, "pixel" | "bongo") {
        return true;
    }
    if let Some(slug) = skin.strip_prefix("custom:") {
        return !slug.is_empty()
            && slug.len() <= 48
            && slug
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    }
    false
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
    // 2026-12-14：可选 20-20-20 护眼微提醒（默认关闭零打扰，按需开启，复用喝水免打扰与离开顺延调度器）。
    #[serde(default)]
    pub eye_care_enabled: bool,
    #[serde(default = "default_eye_care_interval")]
    pub eye_care_interval_minutes: i64,
    // 2026-12-15：顶部菜单栏极简常驻状态（专注分钟 / AI 运行数 / ! / 🌙）与前台应用自动静默名单。
    #[serde(default = "default_true")]
    pub tray_status_enabled: bool,
    #[serde(default)]
    pub quiet_apps: Vec<String>,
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
            eye_care_enabled: false,
            eye_care_interval_minutes: default_eye_care_interval(),
            tray_status_enabled: true,
            quiet_apps: Vec::new(),
        }
    }
}

impl Settings {
    pub(crate) fn validate(&self) -> Result<()> {
        if !is_valid_skin_id(&self.skin) || !["pet", "capsule"].contains(&self.compact_mode.as_str())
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
        if !(5..=180).contains(&self.eye_care_interval_minutes) {
            return Err("护眼提醒间隔需为 5–180 分钟".into());
        }
        if self.quiet_apps.len() > 30
            || self.quiet_apps.iter().any(|s| s.trim().chars().count() > 64)
        {
            return Err("应用静默名单最多 30 项，单项不超过 64 字".into());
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
    pub(crate) fn is_lunar(&self) -> bool {
        self.calendar.as_deref() == Some("lunar")
    }
    pub(crate) fn resolved_planned_date(&self, today: NaiveDate) -> Result<Option<String>> {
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
    pub(crate) fn meta(&self) -> TaskMeta {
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
    pub(crate) fn validate(&self) -> Result<()> {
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

// 2026-12-14：可选 20-20-20 护眼微提醒运行态（与喝水共享免打扰与离开工位顺延，并互斥防堆叠）。
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct EyeCare {
    pub pending: bool,
    pub next_at: DateTime<Local>,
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

// 2026-12-14：近 7 天单日节律统计（用于周节律热力条与 Markdown 周报复制）。
#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DailyStat {
    pub date: String,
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
    // 2026-12-14：护眼微提醒与近 7 天节律统计。
    pub eye_care: EyeCare,
    pub stats: Stats,
    pub weekly_stats: Vec<DailyStat>,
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

// 2026-12-14：高频轻量增量载荷（仅 ~300 字节），驱动每秒计时与传感态同步，替代全量 Snapshot 广播。
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TickState {
    pub today: String,
    pub focus: Option<Focus>,
    pub focus_end_prompt: Option<FocusEndPrompt>,
    pub hydration: Hydration,
    pub eye_care: EyeCare,
    pub reminder: Option<crate::features::Reminder>,
    pub dnd_active: bool,
    pub auto_dnd_active: bool,
    pub auto_dnd_reason: Option<String>,
    pub away_active: bool,
    pub system_sleepy: bool,
    pub today_focus_seconds: i64,
    pub dnd_mode: String,
    pub dnd_until: Option<String>,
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
    // 2026-12-14：20-20-20 护眼微提醒确认与稍后推迟。
    ConfirmEyeCare,
    SnoozeEyeCare,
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
    // 2026-12-14：护眼提醒触发、跨日翻转与状态变更标志。
    pub eye_care_due: bool,
    pub day_rolled_over: bool,
    pub state_changed: bool,
}
