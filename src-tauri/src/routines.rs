// 2026-11-30：计划模板、版本与每日实例的唯一业务入口，历史不随模板修改。
use crate::{
    features::{self as f, Reminder},
    store::{db, id, Result, Store},
};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveTime};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub title: String,
    pub note: String,
    pub start_date: String,
    pub time: String,
    pub weekdays: Vec<u32>,
    pub focus_minutes: i64,
    pub remind: bool,
    pub active: bool,
}
impl Draft {
    pub fn validate(&self) -> Result<()> {
        if self.title.trim().is_empty()
            || self.title.chars().count() > 200
            || self.note.chars().count() > 5000
            || !(1..=240).contains(&self.focus_minutes)
            || self.weekdays.is_empty()
            || self.weekdays.iter().any(|d| !(1..=7).contains(d))
        {
            return Err("请填写标题、至少一个重复日与 1–240 分钟专注时长".into());
        }
        NaiveDate::parse_from_str(&self.start_date, "%Y-%m-%d").map_err(|_| "开始日期无效")?;
        NaiveTime::parse_from_str(&self.time, "%H:%M").map_err(|_| "时间应为 HH:MM")?;
        Ok(())
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub from: String,
    pub draft: Draft,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Plan {
    pub id: String,
    pub versions: Vec<Version>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub rule_id: String,
    pub date: String,
    pub status: String,
    pub time: String,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanView {
    pub id: String,
    pub draft: Draft,
    pub expected: usize,
    pub completed: usize,
    pub skipped: usize,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayView {
    pub rule_id: String,
    pub task_id: Option<String>,
    pub date: String,
    pub title: String,
    pub time: String,
    pub status: String,
}
#[derive(Serialize, Deserialize, Default)]
pub struct Snapshot {
    pub plans: Vec<PlanView>,
    pub days: Vec<DayView>,
}
pub fn validate_record(v: &str) -> Result<()> {
    let p: Plan = serde_json::from_str(v).map_err(|_| "计划备份无效")?;
    if p.id.is_empty() || p.versions.is_empty() {
        return Err("计划版本为空".into());
    }
    for v in p.versions {
        NaiveDate::parse_from_str(&v.from, "%Y-%m-%d").map_err(|_| "计划版本日期无效")?;
        v.draft.validate()?;
    }
    Ok(())
}
pub fn validate_day(v: &str) -> Result<()> {
    let d: Day = serde_json::from_str(v).map_err(|_| "每日记录无效")?;
    NaiveDate::parse_from_str(&d.date, "%Y-%m-%d").map_err(|_| "每日记录日期无效")?;
    NaiveTime::parse_from_str(&d.time, "%H:%M").map_err(|_| "每日时间无效")?;
    if !["pending", "skipped", "completed"].contains(&d.status.as_str()) {
        return Err("每日状态无效".into());
    }
    Ok(())
}
fn version<'a>(p: &'a Plan, date: &str) -> Option<&'a Draft> {
    p.versions
        .iter()
        .filter(|v| v.from.as_str() <= date)
        .max_by_key(|v| &v.from)
        .map(|v| &v.draft)
}
fn matches(d: &Draft, date: NaiveDate) -> bool {
    d.active
        && date.to_string() >= d.start_date
        && d.weekdays.contains(&date.weekday().number_from_monday())
}
fn legacy(c: &Connection) -> Result<Vec<Plan>> {
    let mut q = db(c.prepare(
        "SELECT id,title,note,anchor_date,repeat_rule,active FROM rules WHERE repeat_rule<>'yearly' ORDER BY rowid",
    ))?;
    let rows = db(q.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, bool>(5)?,
        ))
    }))?;
    let mut out = vec![];
    for r in rows {
        let (id, title, note, start, rule, active) = db(r)?;
        if let Some(p) = f::get::<Plan>(c, "routine", &id)? {
            out.push(p);
            continue;
        }
        let date = NaiveDate::parse_from_str(&start, "%Y-%m-%d").map_err(|_| "重复日期无效")?;
        let weekdays = match rule.as_str() {
            "weekdays" => vec![1, 2, 3, 4, 5],
            "weekly" => vec![date.weekday().number_from_monday()],
            _ => vec![1, 2, 3, 4, 5, 6, 7],
        };
        out.push(Plan {
            id,
            versions: vec![Version {
                from: start.clone(),
                draft: Draft {
                    title,
                    note,
                    start_date: start,
                    time: "09:00".into(),
                    weekdays,
                    focus_minutes: 25,
                    remind: false,
                    active,
                },
            }],
        });
    }
    Ok(out)
}
fn day(c: &Connection, rid: &str, date: &str) -> Result<Option<Day>> {
    f::get(c, "day", &format!("{rid}:{date}"))
}
fn ensure(c: &Connection, p: &Plan, d: &Draft, date: &str, now: DateTime<Local>) -> Result<()> {
    db(c.execute("INSERT OR IGNORE INTO tasks(id,title,planned_date,important,note,repeat_rule,rule_id,created_at) VALUES(?1,?2,?3,0,?4,'daily',?5,?6)",params![id(),d.title.trim(),date,d.note,p.id,now.to_rfc3339()]))?;
    Ok(())
}
pub fn materialize(c: &Connection, now: DateTime<Local>) -> Result<()> {
    let date = now.date_naive();
    for p in legacy(c)? {
        if let Some(d) = version(&p, &date.to_string()) {
            if matches(d, date) {
                ensure(c, &p, d, &date.to_string(), now)?;
            }
        }
    }
    Ok(())
}
pub fn snapshot(c: &Connection, now: DateTime<Local>) -> Result<Snapshot> {
    let today = now.date_naive();
    let monday = today - Duration::days(today.weekday().num_days_from_monday() as i64);
    let mut out = Snapshot::default();
    for p in legacy(c)? {
        let current = p
            .versions
            .iter()
            .max_by_key(|v| &v.from)
            .unwrap()
            .draft
            .clone();
        let mut view = PlanView {
            id: p.id.clone(),
            draft: current,
            expected: 0,
            completed: 0,
            skipped: 0,
        };
        for n in -14..=6 {
            let date = if n < 0 {
                today + Duration::days(n)
            } else {
                monday + Duration::days(n)
            };
            let ds = date.to_string();
            if out.days.iter().any(|d| d.rule_id == p.id && d.date == ds) {
                continue;
            }
            let Some(d) = version(&p, &ds) else { continue };
            if !matches(d, date) {
                continue;
            }
            let task: Option<(String, Option<String>)> = db(c
                .query_row(
                    "SELECT id,completed_at FROM tasks WHERE rule_id=?1 AND planned_date=?2",
                    params![p.id, ds],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional())?;
            let override_ = day(c, &p.id, &ds)?;
            let status = if task.as_ref().is_some_and(|t| t.1.is_some()) {
                "completed"
            } else if override_.as_ref().is_some_and(|d| d.status == "skipped") {
                "skipped"
            } else if date < today {
                "unrecorded"
            } else if date == today {
                "pending"
            } else {
                "scheduled"
            };
            if date >= monday && date <= monday + Duration::days(6) {
                view.expected += 1;
                if status == "completed" {
                    view.completed += 1
                }
                if status == "skipped" {
                    view.skipped += 1
                }
            }
            out.days.push(DayView {
                rule_id: p.id.clone(),
                task_id: task.map(|t| t.0),
                date: ds,
                title: task_title(c, &p.id, &date.to_string())?.unwrap_or(d.title.clone()),
                time: override_.map(|d| d.time).unwrap_or(d.time.clone()),
                status: status.into(),
            });
        }
        out.plans.push(view);
    }
    out.days
        .sort_by(|a, b| b.date.cmp(&a.date).then(a.time.cmp(&b.time)));
    Ok(out)
}
fn task_title(c: &Connection, id: &str, date: &str) -> Result<Option<String>> {
    db(c.query_row(
        "SELECT title FROM tasks WHERE rule_id=?1 AND planned_date=?2",
        params![id, date],
        |r| r.get(0),
    )
    .optional())
}
pub fn skipped(c: &Connection, rid: &str, date: &str) -> Result<bool> {
    Ok(day(c, rid, date)?.is_some_and(|d| d.status == "skipped"))
}
pub fn minutes(c: &Connection, rid: &str, date: &str) -> Result<Option<i64>> {
    Ok(f::get::<Plan>(c, "routine", rid)?.and_then(|p| version(&p, date).map(|d| d.focus_minutes)))
}
// 2026-12-14：从已有固定计划快照直接计算今日待提醒项，避免 snapshot() 内重复查询数据库。
pub fn reminders_from_snapshot(s: &Snapshot, now: DateTime<Local>) -> Result<Vec<Reminder>> {
    let today_str = now.date_naive().to_string();
    let mut out = vec![];
    for d in s
        .days
        .iter()
        .filter(|d| d.date == today_str && d.status == "pending")
    {
        let Some(p) = s.plans.iter().find(|p| p.id == d.rule_id) else {
            continue;
        };
        let time = NaiveTime::parse_from_str(&d.time, "%H:%M").map_err(|_| "计划时间无效")?;
        let delta = now.time() - time;
        if p.draft.remind && (0..=7200).contains(&delta.num_seconds()) {
            out.push(Reminder {
                kind: "routine".into(),
                id: format!("routine:{}:{}", d.rule_id, d.date),
                title: d.title.clone(),
                next_at: now,
            });
        }
    }
    Ok(out)
}
// 2026-12-14：独立提醒检查仅查询当日计划实例，避免扫描 21 天历史记录。
pub fn reminders(c: &Connection, now: DateTime<Local>) -> Result<Vec<Reminder>> {
    let today = now.date_naive();
    let ds = today.to_string();
    let mut out = vec![];
    for p in legacy(c)? {
        let Some(d) = version(&p, &ds) else {
            continue;
        };
        if !matches(d, today) {
            continue;
        }
        let current_remind = p
            .versions
            .iter()
            .max_by_key(|v| &v.from)
            .is_some_and(|v| v.draft.remind);
        if !current_remind {
            continue;
        }
        let task: Option<(Option<String>, String)> = db(c
            .query_row(
                "SELECT completed_at, title FROM tasks WHERE rule_id=?1 AND planned_date=?2",
                params![p.id, ds],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional())?;
        if task.as_ref().is_some_and(|t| t.0.is_some()) {
            continue;
        }
        let override_ = day(c, &p.id, &ds)?;
        if override_.as_ref().is_some_and(|x| x.status == "skipped") {
            continue;
        }
        let time_str = override_
            .as_ref()
            .map(|x| x.time.as_str())
            .unwrap_or(d.time.as_str());
        let time = NaiveTime::parse_from_str(time_str, "%H:%M").map_err(|_| "计划时间无效")?;
        let delta = now.time() - time;
        if (0..=7200).contains(&delta.num_seconds()) {
            let title = task.map(|t| t.1).unwrap_or_else(|| d.title.clone());
            out.push(Reminder {
                kind: "routine".into(),
                id: format!("routine:{}:{ds}", p.id),
                title,
                next_at: now,
            });
        }
    }
    Ok(out)
}
impl Store {
    pub(crate) fn save_routine(
        &mut self,
        rid: Option<String>,
        mut draft: Draft,
        now: DateTime<Local>,
    ) -> Result<()> {
        draft.title = draft.title.trim().into();
        draft.weekdays.sort();
        draft.weekdays.dedup();
        draft.validate()?;
        let rid = rid.unwrap_or_else(id);
        let mut p = legacy(&self.conn)?
            .into_iter()
            .find(|p| p.id == rid)
            .unwrap_or(Plan {
                id: rid.clone(),
                versions: vec![],
            });
        let from = if p.versions.is_empty() {
            now.date_naive()
        } else {
            now.date_naive() + Duration::days(1)
        }
        .to_string();
        p.versions.retain(|v| v.from != from);
        p.versions.push(Version {
            from,
            draft: draft.clone(),
        });
        db(self.conn.execute("INSERT INTO rules(id,title,note,important,repeat_rule,anchor_date,active) VALUES(?1,?2,?3,0,'daily',?4,?5) ON CONFLICT(id) DO UPDATE SET title=excluded.title,note=excluded.note,anchor_date=excluded.anchor_date,active=excluded.active",params![rid,draft.title,draft.note,draft.start_date,draft.active]))?;
        f::put(&self.conn, "routine", &rid, &p)?;
        materialize(&self.conn, now)?;
        Ok(())
    }
    pub(crate) fn routine_day(
        &mut self,
        rid: String,
        date: String,
        status: String,
        time: String,
        now: DateTime<Local>,
    ) -> Result<()> {
        let d = Day {
            rule_id: rid.clone(),
            date: date.clone(),
            status: status.clone(),
            time,
        };
        validate_day(&serde_json::to_string(&d).unwrap())?;
        if date > now.date_naive().to_string() {
            return Err("未来的记录请等到当天再填写".into());
        }
        let p = legacy(&self.conn)?
            .into_iter()
            .find(|p| p.id == rid)
            .ok_or("找不到这项计划")?;
        let draft = version(&p, &date).ok_or("该日期尚未创建计划")?;
        if !matches(draft, NaiveDate::parse_from_str(&date, "%Y-%m-%d").unwrap()) {
            return Err("该日期没有安排此计划".into());
        }
        ensure(&self.conn, &p, draft, &date, now)?;
        let tid: String = db(self.conn.query_row(
            "SELECT id FROM tasks WHERE rule_id=?1 AND planned_date=?2",
            params![rid, date],
            |r| r.get(0),
        ))?;
        if self
            .focus
            .as_ref()
            .is_some_and(|f| f.task_id.as_deref() == Some(&tid))
        {
            return Err("请先结束这项任务的专注，再修改记录".into());
        }
        db(self.conn.execute(
            "UPDATE tasks SET completed_at=?1,completed_date=?2 WHERE id=?3",
            params![
                if status == "completed" {
                    Some(now.to_rfc3339())
                } else {
                    None
                },
                if status == "completed" {
                    Some(date.clone())
                } else {
                    None
                },
                tid
            ],
        ))?;
        f::put(&self.conn, "day", &format!("{rid}:{date}"), &d)
    }
}
