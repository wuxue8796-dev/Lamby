// 2026-11-30：扩展记录的统一存取、迁移与提醒队列；所有写入参与用户动作事务。
use crate::store::{db, yearly_date_for_year, Result, Store, Task, TaskMeta};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveTime};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
#[derive(Clone, Serialize, Deserialize)]
pub struct Record {
    pub kind: String,
    pub id: String,
    pub value: String,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub kind: String,
    pub id: String,
    pub title: String,
    pub next_at: DateTime<Local>,
}
pub fn get<T: DeserializeOwned>(c: &Connection, kind: &str, id: &str) -> Result<Option<T>> {
    let v: Option<String> = db(c
        .query_row(
            "SELECT value FROM features WHERE kind=?1 AND id=?2",
            params![kind, id],
            |r| r.get(0),
        )
        .optional())?;
    v.map(|v| serde_json::from_str(&v).map_err(|e| e.to_string()))
        .transpose()
}
pub fn all<T: DeserializeOwned>(c: &Connection, kind: &str) -> Result<Vec<T>> {
    let mut q = db(c.prepare("SELECT value FROM features WHERE kind=?1 ORDER BY id"))?;
    let v = db(q.query_map([kind], |r| r.get::<_, String>(0)))?;
    v.map(|v| serde_json::from_str(&db(v)?).map_err(|e| e.to_string()))
        .collect()
}
pub fn put<T: Serialize>(c: &Connection, kind: &str, id: &str, value: &T) -> Result<()> {
    db(c.execute("INSERT INTO features(kind,id,value) VALUES(?1,?2,?3) ON CONFLICT(kind,id) DO UPDATE SET value=excluded.value WHERE value<>excluded.value",params![kind,id,serde_json::to_string(value).map_err(|e|e.to_string())?]))?;
    Ok(())
}
// 2026-12-14：启动与跨日时自动清理 30 天前的过期 notice 去重记录（未来永久静默记录时间戳远大于 now，不会被误删）。
pub fn prune_old_notices(c: &Connection, now: DateTime<Local>) -> Result<usize> {
    let cutoff = now - Duration::days(30);
    let mut stmt = db(c.prepare("SELECT id, value FROM features WHERE kind='notice'"))?;
    let rows = db(stmt.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    }))?;
    let mut expired_ids = Vec::new();
    for row in rows {
        let (notice_id, raw) = db(row)?;
        if let Ok(ts) = serde_json::from_str::<DateTime<Local>>(&raw) {
            if ts < cutoff {
                expired_ids.push(notice_id);
            }
        }
    }
    let count = expired_ids.len();
    for notice_id in expired_ids {
        db(c.execute(
            "DELETE FROM features WHERE kind='notice' AND id=?1",
            [notice_id],
        ))?;
    }
    Ok(count)
}
pub fn export(c: &Connection) -> Result<Vec<Record>> {
    let mut q = db(c.prepare("SELECT kind,id,value FROM features ORDER BY kind,id"))?;
    let rows = db(q.query_map([], |r| {
        Ok(Record {
            kind: r.get(0)?,
            id: r.get(1)?,
            value: r.get(2)?,
        })
    }))?;
    db(rows.collect())
}
pub fn import(c: &Connection, records: &[Record]) -> Result<()> {
    let mut aliases = std::collections::HashMap::<String, String>::new();
    // 2026-11-30：先合并词条，修正过拼写的词也按规范化英文去重，再映射复习历史。
    for r in records.iter().filter(|r| r.kind == "word") {
        validate(r)?;
        let w: crate::vocabulary::Word =
            serde_json::from_str(&r.value).map_err(|_| "词条备份无效")?;
        let existing = all::<crate::vocabulary::Word>(c, "word")?
            .into_iter()
            .find(|x| x.normalized == w.normalized);
        if let Some(existing) = existing {
            aliases.insert(w.id, existing.id);
        } else {
            if get::<crate::vocabulary::Word>(c, "word", &w.id)?.is_some() {
                return Err("词条编号与现有内容冲突，请先另存备份".into());
            }
            db(c.execute(
                "INSERT INTO features(kind,id,value) VALUES(?1,?2,?3)",
                params![r.kind, r.id, r.value],
            ))?;
        }
    }
    for r in records.iter().filter(|r| r.kind != "word") {
        validate(r)?;
        let value = if r.kind == "review" {
            let mut review: crate::vocabulary::Review =
                serde_json::from_str(&r.value).map_err(|_| "复习记录无效")?;
            if let Some(id) = aliases.get(&review.word_id) {
                review.word_id = id.clone();
            }
            serde_json::to_string(&review).map_err(|e| e.to_string())?
        } else {
            r.value.clone()
        };
        db(c.execute(
            "INSERT OR IGNORE INTO features(kind,id,value) VALUES(?1,?2,?3)",
            params![r.kind, r.id, value],
        ))?;
    }
    crate::vocabulary::reconcile(c)?;
    Ok(())
}
pub fn validate(r: &Record) -> Result<()> {
    if r.id.is_empty() || r.id.len() > 1000 || r.value.len() > 100_000 {
        return Err("扩展备份记录无效".into());
    }
    let value: serde_json::Value =
        serde_json::from_str(&r.value).map_err(|_| "备份扩展格式无效")?;
    if ["routine", "word", "review"].contains(&r.kind.as_str())
        && value["id"].as_str() != Some(r.id.as_str())
    {
        return Err("备份记录编号不一致".into());
    }
    if r.kind == "day"
        && r.id
            != format!(
                "{}:{}",
                value["ruleId"].as_str().unwrap_or(""),
                value["date"].as_str().unwrap_or("")
            )
    {
        return Err("每日记录编号无效".into());
    }
    if r.kind == "vocab_prefs" && r.id != "settings" {
        return Err("复习设置编号无效".into());
    }
    match r.kind.as_str() {
        "routine" => crate::routines::validate_record(&r.value),
        "day" => crate::routines::validate_day(&r.value),
        "word" | "review" | "vocab_prefs" | "vocab_reminders" => {
            crate::vocabulary::validate_record(&r.kind, &r.value)
        }
        "notice" => {
            serde_json::from_str::<DateTime<Local>>(&r.value).map_err(|_| "提醒记录无效")?;
            Ok(())
        }
        "task_meta" => {
            let meta: TaskMeta =
                serde_json::from_str(&r.value).map_err(|_| "任务扩展设置无效")?;
            meta.validate()
        }
        _ => Err("备份包含未知数据类型".into()),
    }
}
// 2026-12-01：计算任务与每年纪念日的提前提醒（支持跨年边界，如 1 月 1 日提前 1 天于 12 月 31 日触发）。
fn task_reminders(tasks: &[Task], now: DateTime<Local>) -> Result<Vec<Reminder>> {
    let today = now.date_naive();
    let mut out = vec![];
    for task in tasks {
        if task.archived || task.completed_at.is_some() {
            continue;
        }
        let (Some(date_str), Some(days_before), Some(time_str)) = (
            task.planned_date.as_deref(),
            task.remind_days_before,
            task.remind_time.as_deref(),
        ) else {
            continue;
        };
        let Ok(anchor) = NaiveDate::parse_from_str(date_str, "%Y-%m-%d") else {
            continue;
        };
        let Ok(remind_time) = NaiveTime::parse_from_str(time_str, "%H:%M") else {
            continue;
        };
        let mut event_dates = Vec::new();
        if task.repeat_rule == "yearly" && task.calendar.as_deref() == Some("lunar") {
            // 2026-12-01：阴历生日/节日按离线农历表换算当年与前后跨年公历日期，确保提前提醒不漏报。
            if let (Some(m), Some(d)) = (task.lunar_month, task.lunar_day) {
                for candidate in crate::lunar::lunar_occurrences_near(m, d, today) {
                    if candidate >= anchor {
                        event_dates.push(candidate);
                    }
                }
            }
        } else if task.repeat_rule == "yearly" {
            for y in [today.year(), today.year() + 1] {
                if y >= anchor.year() {
                    let candidate = yearly_date_for_year(anchor, y);
                    if candidate >= anchor {
                        event_dates.push(candidate);
                    }
                }
            }
        } else {
            event_dates.push(anchor);
        }
        for event_date in event_dates {
            let remind_date = event_date - Duration::days(days_before);
            if remind_date == today && now.time() >= remind_time {
                let title = if days_before == 0 {
                    if task.repeat_rule == "yearly" {
                        format!("今天是：{}", task.title)
                    } else {
                        task.title.clone()
                    }
                } else if days_before == 1 {
                    format!(
                        "明天是：{}（{:02}-{:02}）",
                        task.title,
                        event_date.month(),
                        event_date.day()
                    )
                } else {
                    format!(
                        "{} 天后：{}（{:02}-{:02}）",
                        days_before,
                        task.title,
                        event_date.month(),
                        event_date.day()
                    )
                };
                out.push(Reminder {
                    // 2026-12-02：每年节日/纪念日（含当天提醒）统一标记为 task_upcoming，点击提醒气泡直达「节日与纪念」视图。
                    kind: if task.repeat_rule == "yearly" || event_date != today {
                        "task_upcoming".into()
                    } else {
                        "task_today".into()
                    },
                    id: format!("task:{}:{}", task.id, event_date),
                    title,
                    next_at: now,
                });
            }
        }
    }
    Ok(out)
}

impl Store {
    // 2026-11-30：同一提醒的系统通知跨焦点切换和重启去重，气泡仍保留操作入口。
    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn claim_reminder_notification(
        &self,
        reminder_id: &str,
        now: DateTime<Local>,
    ) -> Result<bool> {
        let key = format!("notified:{reminder_id}");
        if get::<DateTime<Local>>(&self.conn, "notice", &key)?.is_some() {
            return Ok(false);
        }
        put(&self.conn, "notice", &key, &now)?;
        Ok(true)
    }

    fn first_unseen_reminder(
        &self,
        candidates: Vec<Reminder>,
        now: DateTime<Local>,
    ) -> Result<Option<Reminder>> {
        for r in candidates {
            let seen: Option<DateTime<Local>> = get(&self.conn, "notice", &r.id)?;
            if seen.is_none_or(|t| t <= now) {
                return Ok(Some(r));
            }
        }
        Ok(None)
    }

    // 2026-12-14：snapshot() 复用已加载的任务、固定计划与词库快照计算提醒，消除重复读库。
    pub(crate) fn reminder_with_context(
        &self,
        tasks: &[Task],
        routines: &crate::routines::Snapshot,
        vocab: &crate::vocabulary::Snapshot,
        now: DateTime<Local>,
    ) -> Result<Option<Reminder>> {
        if self.hydration.paused
            || self.hydration.pending
            || self.focus.as_ref().is_some_and(|f| f.phase != "finished")
        {
            return Ok(None);
        }
        let mut candidates = task_reminders(tasks, now)?;
        candidates.extend(crate::routines::reminders_from_snapshot(routines, now)?);
        if let Some(r) = crate::vocabulary::reminder_from_snapshot(&self.conn, vocab, now)? {
            candidates.push(r)
        }
        self.first_unseen_reminder(candidates, now)
    }

    // 2026-12-14：独立提醒探测仅加载配置了提醒元数据的未完成任务，避免在后台 tick 中触发完整 tasks() 与 sessions 聚合。
    pub(crate) fn reminder(&self, now: DateTime<Local>) -> Result<Option<Reminder>> {
        if self.hydration.paused
            || self.hydration.pending
            || self.focus.as_ref().is_some_and(|f| f.phase != "finished")
        {
            return Ok(None);
        }
        let remind_tasks = self.remindable_tasks()?;
        let mut candidates = task_reminders(&remind_tasks, now)?;
        candidates.extend(crate::routines::reminders(&self.conn, now)?);
        if let Some(r) = crate::vocabulary::reminder(&self.conn, now)? {
            candidates.push(r)
        }
        self.first_unseen_reminder(candidates, now)
    }
    pub(crate) fn dismiss_reminder(&self, snooze: bool, now: DateTime<Local>) -> Result<()> {
        if let Some(r) = self.reminder(now)? {
            let next = if snooze {
                now + Duration::minutes(10)
            } else {
                now + Duration::days(36500)
            };
            put(&self.conn, "notice", &r.id, &next)?;
            if r.kind == "vocabulary" && !snooze {
                crate::vocabulary::reminder_seen(&self.conn, now)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notifications_do_not_repeat_after_interruption_or_restart_state() {
        let now = Local::now();
        let mut store = Store::memory(now).unwrap();
        assert!(store
            .claim_reminder_notification("vocab:today:0", now)
            .unwrap());
        assert!(!store
            .claim_reminder_notification("vocab:today:0", now + Duration::minutes(1))
            .unwrap());
        let backup = store.export_backup().unwrap();
        let mut restored = Store::memory(now).unwrap();
        restored.import_backup(&backup, now).unwrap();
        assert!(!restored
            .claim_reminder_notification("vocab:today:0", now)
            .unwrap());
        assert!(restored
            .claim_reminder_notification("vocab:today:1", now)
            .unwrap());
        let _ = store.snapshot(now).unwrap();
    }

    // 2026-12-14：验证 30 天 notice 清理仅移除过期记录，保留近 30 天内及永久静默记录。
    #[test]
    fn prune_old_notices_removes_expired_and_keeps_recent_or_permanent() {
        let now = Local::now();
        let store = Store::memory(now).unwrap();
        put(&store.conn, "notice", "notified:old", &(now - Duration::days(35))).unwrap();
        put(&store.conn, "notice", "notified:recent", &(now - Duration::days(5))).unwrap();
        put(&store.conn, "notice", "perm:dismissed", &(now + Duration::days(36500))).unwrap();

        let removed = prune_old_notices(&store.conn, now).unwrap();
        assert_eq!(removed, 1);
        assert!(get::<DateTime<Local>>(&store.conn, "notice", "notified:old").unwrap().is_none());
        assert!(get::<DateTime<Local>>(&store.conn, "notice", "notified:recent").unwrap().is_some());
        assert!(get::<DateTime<Local>>(&store.conn, "notice", "perm:dismissed").unwrap().is_some());
    }
}
