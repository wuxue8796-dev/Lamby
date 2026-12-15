// 2026-12-14：从 store.rs 拆出 JSON 备份导出与幂等原子合并逻辑。
use super::{db, Result, Settings, Store, Task, TaskDraft};
use chrono::{DateTime, Local, NaiveDate};
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(super) struct Rule {
    pub id: String,
    pub title: String,
    pub note: String,
    pub important: bool,
    pub repeat_rule: String,
    pub anchor_date: String,
    pub active: bool,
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

impl Store {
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
