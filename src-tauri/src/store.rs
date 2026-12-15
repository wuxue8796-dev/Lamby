// 2026-12-14：拆分 models/backup 子模块；新增高频轻量 TickState、可选 20-20-20 护眼提醒、近 7 天节律统计与 30 天 notice 自动清理。
// 2026-11-30：全部业务语义的唯一入口，前端仅提交动作和显示快照。
mod backup;
mod models;

pub use models::*;

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveTime, Timelike, Weekday};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::Path;
use uuid::Uuid;

pub(crate) fn db<T>(value: rusqlite::Result<T>) -> Result<T> {
    value.map_err(|e| format!("本地数据操作失败：{e}"))
}
pub(crate) fn id() -> String {
    Uuid::new_v4().to_string()
}

pub struct Store {
    pub(crate) conn: Connection,
    pub settings: Settings,
    pub(crate) focus: Option<Focus>,
    pub(crate) focus_end_prompt: Option<FocusEndPrompt>,
    pending_focus_end_trigger: Option<String>,
    pub(crate) hydration: Hydration,
    pub(crate) eye_care: EyeCare,
    last_tick: DateTime<Local>,
    last_date: NaiveDate,
    presence_tracker: crate::presence::PresenceTracker,
}

impl Store {
    pub fn open(path: &Path, now: DateTime<Local>) -> Result<Self> {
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
        // 2026-12-14：兼容已升至 v2 的老数据库，启动时幂等补齐 sessions(task_id, kind) 索引。
        db(conn.execute(
            "CREATE INDEX IF NOT EXISTS sessions_task_id ON sessions(task_id, kind)",
            [],
        ))?;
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
        let mut eye_care: EyeCare = Self::load(&conn, "eye_care")?.unwrap_or(EyeCare {
            pending: false,
            next_at: now + Duration::minutes(settings.eye_care_interval_minutes),
        });
        if eye_care.next_at < now && !eye_care.pending {
            eye_care.next_at = now + Duration::minutes(settings.eye_care_interval_minutes);
        }
        let mut s = Self {
            conn,
            settings,
            focus,
            focus_end_prompt: None,
            pending_focus_end_trigger: None,
            hydration,
            eye_care,
            last_tick: now,
            last_date: now.date_naive(),
            presence_tracker: crate::presence::PresenceTracker::default(),
        };
        if previous_tick.date_naive() != now.date_naive() {
            s.rollover_focus(previous_tick)?;
        }
        // 2026-12-14：启动时清理 30 天前过期的 notice 记录，防止 features 表只增不减。
        let _ = crate::features::prune_old_notices(&s.conn, now);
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
            ("eye_care", serde_json::to_string(&self.eye_care)),
            ("last_tick", serde_json::to_string(&self.last_tick)),
        ] {
            // 2026-11-30：闲置桌宠不持续写入心跳，仅运行中的专注需要逐秒保存。
            if key == "last_tick" && !self.focus.as_ref().is_some_and(|f| f.phase == "running") {
                continue;
            }
            db(self.conn.execute(
                "INSERT INTO state(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value WHERE state.value<>excluded.value",
                params![key, value.map_err(|e| e.to_string())?],
            ))?;
        }
        Ok(())
    }

    pub(super) fn rows<T, F: FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>>(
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
        // 2026-12-14：将每行相关子查询改为单次 GROUP BY 聚合 + sessions(task_id, kind) 索引，避免 O(N*M) 扫描。
        let mut meta_stmt =
            db(self.conn.prepare("SELECT id, value FROM features WHERE kind='task_meta'"))?;
        let meta_rows = db(meta_stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        }))?;
        let mut meta_map = HashMap::<String, TaskMeta>::new();
        for row in meta_rows {
            let (tid, raw) = db(row)?;
            if let Ok(m) = serde_json::from_str::<TaskMeta>(&raw) {
                meta_map.insert(tid, m);
            }
        }
        let mut list = self.rows(
            "SELECT t.id,t.title,t.planned_date,t.important,t.note,t.repeat_rule,t.rule_id,t.completed_at,t.completed_date,t.archived,t.created_at,COALESCE(s.focus_seconds,0) \
             FROM tasks t \
             LEFT JOIN (SELECT task_id, SUM(seconds) AS focus_seconds FROM sessions WHERE kind='focus' AND task_id IS NOT NULL GROUP BY task_id) s ON s.task_id=t.id \
             ORDER BY t.important DESC,t.created_at DESC,t.id",
            |r| {
                Ok(Task {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    planned_date: r.get(2)?,
                    important: r.get(3)?,
                    note: r.get(4)?,
                    repeat_rule: r.get(5)?,
                    rule_id: r.get(6)?,
                    completed_at: r.get(7)?,
                    completed_date: r.get(8)?,
                    archived: r.get(9)?,
                    created_at: r.get(10)?,
                    focus_seconds: r.get(11)?,
                    focus_minutes: None,
                    break_minutes: None,
                    focus_end_action: None,
                    calendar: None,
                    lunar_month: None,
                    lunar_day: None,
                    remind_days_before: None,
                    remind_time: None,
                })
            },
        )?;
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

    // 2026-12-14：供后台独立提醒检查使用，仅加载带提醒元数据的未完成任务，不扫描 sessions 表。
    pub(crate) fn remindable_tasks(&self) -> Result<Vec<Task>> {
        let mut stmt = db(self.conn.prepare(
            "SELECT t.id,t.title,t.planned_date,t.important,t.note,t.repeat_rule,t.rule_id,t.completed_at,t.completed_date,t.archived,t.created_at,f.value \
             FROM tasks t \
             INNER JOIN features f ON f.kind='task_meta' AND f.id=t.id \
             WHERE t.archived=0 AND t.completed_at IS NULL AND t.planned_date IS NOT NULL \
             ORDER BY t.important DESC,t.created_at DESC,t.id",
        ))?;
        let rows = db(stmt.query_map([], |r| {
            Ok((
                Task {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    planned_date: r.get(2)?,
                    important: r.get(3)?,
                    note: r.get(4)?,
                    repeat_rule: r.get(5)?,
                    rule_id: r.get(6)?,
                    completed_at: r.get(7)?,
                    completed_date: r.get(8)?,
                    archived: r.get(9)?,
                    created_at: r.get(10)?,
                    focus_seconds: 0,
                    focus_minutes: None,
                    break_minutes: None,
                    focus_end_action: None,
                    calendar: None,
                    lunar_month: None,
                    lunar_day: None,
                    remind_days_before: None,
                    remind_time: None,
                },
                r.get::<_, String>(11)?,
            ))
        }))?;
        let mut out = Vec::new();
        for row in rows {
            let (mut task, raw) = db(row)?;
            if let Ok(m) = serde_json::from_str::<TaskMeta>(&raw) {
                if m.remind_days_before.is_some() && m.remind_time.is_some() {
                    task.focus_minutes = m.focus_minutes;
                    task.break_minutes = m.break_minutes;
                    task.focus_end_action = m.focus_end_action;
                    task.calendar = m.calendar;
                    task.lunar_month = m.lunar_month;
                    task.lunar_day = m.lunar_day;
                    task.remind_days_before = m.remind_days_before;
                    task.remind_time = m.remind_time;
                    out.push(task);
                }
            }
        }
        Ok(out)
    }

    fn rules(&self) -> Result<Vec<backup::Rule>> {
        self.rows(
            "SELECT id,title,note,important,repeat_rule,anchor_date,active FROM rules",
            |r| {
                Ok(backup::Rule {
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

    pub(super) fn materialize(&mut self, now: DateTime<Local>) -> Result<()> {
        crate::routines::materialize(&self.conn, now)
    }

    // 2026-12-14：单次范围 GROUP BY 聚合近 7 天（含今天）专注时长、完成任务数与喝水次数。
    fn weekly_stats(&self, today: NaiveDate) -> Result<Vec<DailyStat>> {
        let start = today - Duration::days(6);
        let start_str = start.to_string();
        let end_str = today.to_string();

        let mut focus_map = HashMap::<String, i64>::new();
        {
            let mut stmt = db(self.conn.prepare(
                "SELECT recorded_date, COALESCE(SUM(seconds),0) FROM sessions \
                 WHERE kind='focus' AND recorded_date BETWEEN ?1 AND ?2 GROUP BY recorded_date",
            ))?;
            let rows = db(stmt.query_map(params![&start_str, &end_str], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            }))?;
            for row in rows {
                let (d, secs) = db(row)?;
                focus_map.insert(d, secs);
            }
        }

        let mut tasks_map = HashMap::<String, i64>::new();
        {
            let mut stmt = db(self.conn.prepare(
                "SELECT completed_date, COUNT(*) FROM tasks \
                 WHERE archived=0 AND completed_date BETWEEN ?1 AND ?2 GROUP BY completed_date",
            ))?;
            let rows = db(stmt.query_map(params![&start_str, &end_str], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            }))?;
            for row in rows {
                let (d, cnt) = db(row)?;
                tasks_map.insert(d, cnt);
            }
        }

        let mut water_map = HashMap::<String, i64>::new();
        {
            let mut stmt = db(self.conn.prepare(
                "SELECT recorded_date, COUNT(*) FROM drinks \
                 WHERE recorded_date BETWEEN ?1 AND ?2 GROUP BY recorded_date",
            ))?;
            let rows = db(stmt.query_map(params![&start_str, &end_str], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            }))?;
            for row in rows {
                let (d, cnt) = db(row)?;
                water_map.insert(d, cnt);
            }
        }

        let live_focus = self
            .focus
            .as_ref()
            .filter(|f| f.kind == "focus" && !f.recorded)
            .map(|f| (f.elapsed_seconds - f.recorded_seconds).max(0))
            .unwrap_or(0);

        let mut out = Vec::with_capacity(7);
        for offset in 0..7 {
            let d = (start + Duration::days(offset)).to_string();
            let extra = if d == end_str { live_focus } else { 0 };
            out.push(DailyStat {
                completed_tasks: *tasks_map.get(&d).unwrap_or(&0),
                focus_seconds: *focus_map.get(&d).unwrap_or(&0) + extra,
                water_count: *water_map.get(&d).unwrap_or(&0),
                date: d,
            });
        }
        Ok(out)
    }

    fn today_focus_seconds(&self, date: &str) -> Result<i64> {
        let mut focus_seconds: i64 = db(self.conn.query_row(
            "SELECT COALESCE(SUM(seconds),0) FROM sessions WHERE recorded_date=?1 AND kind='focus'",
            [date],
            |r| r.get(0),
        ))?;
        if let Some(f) = &self.focus {
            if f.kind == "focus" && !f.recorded {
                focus_seconds += f.elapsed_seconds - f.recorded_seconds;
            }
        }
        Ok(focus_seconds)
    }

    // 2026-12-14：构造高频轻量增量载荷（不含全量任务/计划/词库），供后台计时与传感变化低开销推送。
    pub fn tick_state(
        &self,
        now: DateTime<Local>,
        reminder: Option<crate::features::Reminder>,
    ) -> Result<TickState> {
        let date = now.date_naive().to_string();
        let dnd_active = self.is_dnd_active(now);
        let presence_state = self.presence_tracker.state();
        let auto_dnd_reason = self.effective_auto_dnd_reason();
        let auto_dnd_active = auto_dnd_reason.is_some();
        Ok(TickState {
            today_focus_seconds: self.today_focus_seconds(&date)?,
            today: date,
            focus: self.focus.clone(),
            focus_end_prompt: self.focus_end_prompt.clone(),
            hydration: self.hydration.clone(),
            eye_care: self.eye_care.clone(),
            reminder: if dnd_active || presence_state.away_active {
                None
            } else {
                reminder
            },
            dnd_active,
            auto_dnd_active,
            auto_dnd_reason,
            away_active: presence_state.away_active,
            system_sleepy: presence_state.system_sleepy,
            dnd_mode: self.settings.dnd_mode.clone(),
            dnd_until: self.settings.dnd_until.clone(),
        })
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
        let vocab_snapshot = crate::vocabulary::snapshot(&self.conn, now)?;
        let all_tasks = self.tasks()?;
        let dnd_active = self.is_dnd_active(now);
        let presence_state = self.presence_tracker.state();
        let auto_dnd_reason = self.effective_auto_dnd_reason();
        let auto_dnd_active = auto_dnd_reason.is_some();
        // 2026-12-14：复用当前 snapshot 已加载的任务、计划与词库快照计算提醒，不再二次查询数据库。
        let reminder = if dnd_active || presence_state.away_active {
            None
        } else {
            self.reminder_with_context(&all_tasks, &routine_snapshot, &vocab_snapshot, now)?
        };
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
        let map: HashMap<&str, &Task> = tasks.iter().map(|t| (t.id.as_str(), t)).collect();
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
        views.week.sort_by(|a, b| {
            next_date_key(map[a.as_str()]).cmp(&next_date_key(map[b.as_str()]))
        });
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
        let weekly_stats = self.weekly_stats(today)?;
        let today_stat = weekly_stats.last().cloned().unwrap_or_default();
        let daily_note = db(self
            .conn
            .query_row("SELECT text FROM notes WHERE date=?1", [&date], |r| {
                r.get(0)
            })
            .optional())?
        .unwrap_or_default();
        Ok(Snapshot {
            today: date,
            tasks,
            archived_tasks,
            views,
            settings: self.settings.clone(),
            focus: self.focus.clone(),
            focus_end_prompt: self.focus_end_prompt.clone(),
            hydration: self.hydration.clone(),
            eye_care: self.eye_care.clone(),
            stats: Stats {
                completed_tasks: today_stat.completed_tasks,
                focus_seconds: today_stat.focus_seconds,
                water_count: today_stat.water_count,
            },
            weekly_stats,
            daily_note,
            routines: routine_snapshot,
            vocabulary: vocab_snapshot,
            reminder,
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

    // 2026-12-15：单一自动免打扰原因取值入口——会议/演示受 auto_meeting_dnd 开关控制，应用静默名单独立生效。
    fn effective_auto_dnd_reason(&self) -> Option<String> {
        let reason = self.presence_tracker.state().auto_dnd_reason?;
        if reason.starts_with("app:") || self.settings.auto_meeting_dnd {
            Some(reason)
        } else {
            None
        }
    }

    // 2026-12-07：判断自动会议/演示免打扰是否生效（2026-12-15 同时包含应用级自动静默名单）。
    pub fn is_auto_dnd_active(&self) -> bool {
        self.effective_auto_dnd_reason().is_some()
    }

    // 2026-12-03：单一免打扰判定入口；供前端快照、提醒抑制与系统通知共用（2026-12-07 合并自动会议免打扰）。
    pub fn is_dnd_active(&self, now: DateTime<Local>) -> bool {
        self.is_manual_dnd_active(now) || self.is_auto_dnd_active()
    }

    // 2026-12-14：供后台 tick 零开销读取当前离开工位与活跃计时态，避免构造完整 Snapshot。
    pub fn is_away_active(&self) -> bool {
        self.presence_tracker.state().away_active
    }

    pub fn presence_state(&self) -> crate::presence::PresenceState {
        self.presence_tracker.state()
    }

    pub fn has_active_timer(&self) -> bool {
        self.focus.as_ref().is_some_and(|f| f.phase == "running")
            || self.focus_end_prompt.is_some()
    }

    // 2026-12-07：接收系统无感传感采样并推进状态机：处理自动会议静音、离开顺延喝水与护眼及可选离开暂停专注。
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
            quiet_apps: self.settings.quiet_apps.clone(),
        };
        let events = self.presence_tracker.update(probe, &cfg, now);
        let state = self.presence_tracker.state();
        let mut mutated = false;

        if state.auto_dnd_reason.is_some() || state.away_active {
            if self.hydration.pending {
                self.hydration.pending = false;
                mutated = true;
            }
            if self.eye_care.pending {
                self.eye_care.pending = false;
                mutated = true;
            }
        }
        if events.returned_from_away_secs.is_some() {
            // 2026-12-07：离开达到阈值后回到工位，视作已自然休息，温柔顺延下一次喝水与护眼提醒并清掉过期锁屏倒数。
            self.hydration.pending = false;
            self.hydration.next_at =
                now + Duration::minutes(self.settings.hydration_interval_minutes);
            self.eye_care.pending = false;
            self.eye_care.next_at =
                now + Duration::minutes(self.settings.eye_care_interval_minutes);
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
        let mut events = TickEvents::default();
        let mut need_persist = false;
        // 2026-11-30：跨日时先封存前一天的专注段，累计时长仍连续显示。
        if now.date_naive() != previous.date_naive() {
            self.rollover_focus(previous)?;
            let _ = crate::features::prune_old_notices(&self.conn, now);
            need_persist = true;
            events.day_rolled_over = true;
            events.state_changed = true;
        }
        if now.date_naive() != self.last_date {
            self.materialize(now)?;
            self.last_date = now.date_naive();
            need_persist = true;
            events.day_rolled_over = true;
            events.state_changed = true;
        }
        let mut finished_focus: Option<(String, Option<String>, Option<i64>)> = None;
        if let Some(f) = self.focus.as_mut() {
            if f.phase == "running" {
                if delta_millis > 5000 {
                    f.phase = "paused".into();
                    f.interrupted = true;
                    need_persist = true;
                    events.state_changed = true;
                } else {
                    // 2026-11-30：累计毫秒余量，避免频繁操作和调度误差让计时变慢。
                    let prev_elapsed = f.elapsed_seconds;
                    let millis = f.remainder_millis + delta_millis;
                    f.elapsed_seconds = (f.elapsed_seconds + millis / 1000).min(f.planned_seconds);
                    f.remainder_millis = millis % 1000;
                    if f.elapsed_seconds != prev_elapsed {
                        need_persist = true;
                        events.state_changed = true;
                    }
                    if f.elapsed_seconds >= f.planned_seconds {
                        f.phase = "finished".into();
                        events.focus_finished = true;
                        need_persist = true;
                        events.state_changed = true;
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
                let effective_mode =
                    task_action.unwrap_or_else(|| self.settings.focus_end_action.clone());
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
                events.state_changed = true;
            } else {
                let mut trigger: Option<(String, Option<i64>)> = None;
                if let Some(prompt) = self.focus_end_prompt.as_mut() {
                    let millis = prompt.remainder_millis + delta_millis;
                    let step = millis / 1000;
                    prompt.remainder_millis = millis % 1000;
                    if step > 0 {
                        prompt.remaining_seconds -= step;
                        events.state_changed = true;
                        if prompt.remaining_seconds <= 0 {
                            trigger = Some((prompt.mode.clone(), prompt.break_minutes));
                        }
                    }
                }
                if let Some((mode, break_override)) = trigger {
                    self.focus_end_prompt = None;
                    need_persist = true;
                    events.state_changed = true;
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
            need_persist = true;
            events.state_changed = true;
        }
        let dnd_active = self.is_dnd_active(now);
        let away_active = self.presence_tracker.state().away_active;
        let in_hours = self.in_water_hours(now);
        let deferred = self.settings.defer_during_focus
            && self
                .focus
                .as_ref()
                .is_some_and(|f| f.kind == "focus" && f.phase != "finished");
        let prev_hydration_pending = self.hydration.pending;
        let prev_hydration_next = self.hydration.next_at;
        if dnd_active || away_active || !self.settings.hydration_enabled || !in_hours {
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
                self.eye_care.pending = false;
                events.water_due = true;
            }
        }
        if self.hydration.pending != prev_hydration_pending
            || self.hydration.next_at != prev_hydration_next
        {
            need_persist = true;
            events.state_changed = true;
        }

        // 2026-12-14：可选 20-20-20 护眼微提醒，复用免打扰、离开工位、生效时段与专注延后策略，并与喝水互斥防堆叠。
        let prev_eye_pending = self.eye_care.pending;
        let prev_eye_next = self.eye_care.next_at;
        if dnd_active || away_active || !self.settings.eye_care_enabled || !in_hours {
            self.eye_care.pending = false;
            if self.settings.eye_care_enabled && self.eye_care.next_at <= now {
                self.eye_care.next_at =
                    now + Duration::minutes(self.settings.eye_care_interval_minutes);
            }
        } else if self.settings.eye_care_enabled
            && !self.hydration.paused
            && !self.hydration.pending
            && !self.eye_care.pending
            && !deferred
            && now >= self.eye_care.next_at
        {
            if delta > 120 {
                self.eye_care.next_at =
                    now + Duration::minutes(self.settings.eye_care_interval_minutes);
            } else {
                self.eye_care.pending = true;
                events.eye_care_due = true;
            }
        }
        if self.eye_care.pending != prev_eye_pending || self.eye_care.next_at != prev_eye_next {
            need_persist = true;
            events.state_changed = true;
        }

        // 2026-12-14：闲置无变化时跳过 SQLite 写入，避免每秒无效序列化与事务开销。
        if need_persist {
            self.persist()?;
        }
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
            self.eye_care.pending = false;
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
            self.eye_care.clone(),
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
                        self.eye_care.pending = false;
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
                            self.eye_care.pending = false;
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
                // 2026-12-15：支持在全屏休息遮罩中一键延后 5 分钟继续专注（保留 overlay 结束动作，到点再温柔提醒休息）。
                Action::ExtendFocus { minutes } => {
                    if !(1..=60).contains(&minutes) {
                        return Err("延后时长需为 1–60 分钟".into());
                    }
                    let f = self.focus.clone().ok_or("当前没有专注任务")?;
                    self.record_focus(now)?;
                    self.focus_end_prompt = None;
                    let from_break = f.kind == "break";
                    let title = if from_break {
                        if self.settings.language == "en" {
                            "Extended Focus".into()
                        } else {
                            "延后专注".into()
                        }
                    } else {
                        f.title
                    };
                    self.focus = Some(Focus {
                        id: id(),
                        task_id: if from_break { None } else { f.task_id },
                        title,
                        kind: "focus".into(),
                        phase: "running".into(),
                        planned_seconds: minutes * 60,
                        elapsed_seconds: 0,
                        interrupted: false,
                        recorded: false,
                        recorded_seconds: 0,
                        remainder_millis: 0,
                        end_action: if from_break {
                            Some("overlay".into())
                        } else {
                            f.end_action
                        },
                        break_minutes: f.break_minutes,
                    });
                    if self.settings.defer_during_focus {
                        self.hydration.pending = false;
                        self.eye_care.pending = false;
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
                // 2026-12-14：护眼提醒确认与推迟（5 分钟）。
                Action::ConfirmEyeCare => {
                    self.eye_care.pending = false;
                    self.eye_care.next_at =
                        now + Duration::minutes(self.settings.eye_care_interval_minutes);
                }
                Action::SnoozeEyeCare => {
                    self.eye_care.pending = false;
                    self.eye_care.next_at = now + Duration::minutes(5);
                }
                Action::PauseReminders { paused } => {
                    self.hydration.paused = paused;
                    self.hydration.pending = false;
                    self.hydration.next_at =
                        now + Duration::minutes(self.settings.hydration_interval_minutes);
                    self.eye_care.pending = false;
                    self.eye_care.next_at =
                        now + Duration::minutes(self.settings.eye_care_interval_minutes);
                }
                // 2026-12-03：会议/投屏免打扰统一控制入口，开启时立即收敛待确认喝水与护眼提示。
                Action::SetDnd { mode } => match mode.as_str() {
                    "off" => {
                        self.settings.dnd_mode = "off".into();
                        self.settings.dnd_until = None;
                    }
                    "1h" => {
                        self.settings.dnd_mode = "1h".into();
                        self.settings.dnd_until = Some((now + Duration::hours(1)).to_rfc3339());
                        self.hydration.pending = false;
                        self.eye_care.pending = false;
                    }
                    "indefinite" => {
                        self.settings.dnd_mode = "indefinite".into();
                        self.settings.dnd_until = None;
                        self.hydration.pending = false;
                        self.eye_care.pending = false;
                    }
                    _ => return Err("请选择有效的免打扰模式".into()),
                },
                Action::SaveSettings { mut settings } => {
                    // 2026-12-15：清洗应用级静默名单（去空白与重复项）。
                    let mut seen_apps = std::collections::HashSet::new();
                    settings.quiet_apps = settings
                        .quiet_apps
                        .into_iter()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty() && seen_apps.insert(s.to_ascii_lowercase()))
                        .collect();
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
                    if settings.eye_care_enabled != self.settings.eye_care_enabled
                        || settings.eye_care_interval_minutes
                            != self.settings.eye_care_interval_minutes
                        || settings.hydration_start != self.settings.hydration_start
                        || settings.hydration_end != self.settings.hydration_end
                        || settings.weekdays_only != self.settings.weekdays_only
                    {
                        self.eye_care.pending = false;
                        self.eye_care.next_at =
                            now + Duration::minutes(settings.eye_care_interval_minutes);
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
                self.eye_care = previous.3;
                self.focus_end_prompt = previous.4;
                Err(e)
            }
        }
    }
}
