// 2026-11-30：词条归一化、间隔复习和每日提醒额度的唯一业务来源。
use crate::{
    features::{self as f, Reminder},
    store::{id, Result, Store},
};
use chrono::{DateTime, Duration, Local, NaiveTime};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub text: String,
    pub meaning: String,
    pub example: String,
    pub tag: String,
}
impl Draft {
    pub fn validate(&self) -> Result<()> {
        if normalize(&self.text).is_empty()
            || self.text.chars().count() > 200
            || self.meaning.trim().is_empty()
            || self.meaning.chars().count() > 2000
            || self.example.chars().count() > 3000
            || self.tag.chars().count() > 100
        {
            return Err("请填写英文与释义；英文最多 200 字，释义最多 2000 字".into());
        }
        Ok(())
    }
}
pub fn normalize(v: &str) -> String {
    v.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Word {
    pub id: String,
    pub draft: Draft,
    pub normalized: String,
    pub stage: usize,
    pub due_at: DateTime<Local>,
    pub archived: bool,
    pub created_at: DateTime<Local>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub id: String,
    pub word_id: String,
    pub grade: String,
    pub at: DateTime<Local>,
    pub next_at: DateTime<Local>,
    #[serde(default)]
    pub stage: usize,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    pub enabled: bool,
    pub interval_minutes: i64,
    pub start: String,
    pub end: String,
    pub daily_limit: usize,
    pub batch_size: usize,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_minutes: 120,
            start: "09:00".into(),
            end: "21:00".into(),
            daily_limit: 3,
            batch_size: 5,
        }
    }
}
impl Preferences {
    pub fn validate(&self) -> Result<()> {
        let start =
            NaiveTime::parse_from_str(&self.start, "%H:%M").map_err(|_| "复习开始时间无效")?;
        let end = NaiveTime::parse_from_str(&self.end, "%H:%M").map_err(|_| "复习结束时间无效")?;
        if start >= end
            || !(10..=1440).contains(&self.interval_minutes)
            || !(1..=20).contains(&self.daily_limit)
            || !(1..=10).contains(&self.batch_size)
        {
            return Err(
                "复习间隔 10–1440 分钟，每天 1–20 次，每组 1–10 个；结束时间需晚于开始".into(),
            );
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub words: Vec<Word>,
    pub due: Vec<String>,
    pub history: Vec<Review>,
    pub preferences: Preferences,
    pub reviewed_today: usize,
    pub learned: usize,
}
pub fn validate_record(kind: &str, v: &str) -> Result<()> {
    match kind {
        "word" => {
            let w: Word = serde_json::from_str(v).map_err(|_| "词条备份无效")?;
            w.draft.validate()?;
            if w.id.is_empty() || normalize(&w.draft.text) != w.normalized || w.stage > 5 {
                return Err("词条编号或复习阶段无效".into());
            }
        }
        "review" => {
            let r: Review = serde_json::from_str(v).map_err(|_| "复习记录无效")?;
            if r.stage > 5 || !["forget", "fuzzy", "remember"].contains(&r.grade.as_str()) {
                return Err("复习评分无效".into());
            }
        }
        "vocab_reminders" => {
            let _: ReminderState = serde_json::from_str(v).map_err(|_| "复习提醒记录无效")?;
        }
        "vocab_prefs" => {
            let p: Preferences = serde_json::from_str(v).map_err(|_| "复习设置无效")?;
            p.validate()?
        }
        _ => return Err("未知词库记录".into()),
    }
    Ok(())
}
pub fn snapshot(c: &Connection, now: DateTime<Local>) -> Result<Snapshot> {
    let mut words = f::all::<Word>(c, "word")?;
    words.sort_by(|a, b| a.due_at.cmp(&b.due_at));
    let history = f::all::<Review>(c, "review")?;
    let preferences = f::get(c, "vocab_prefs", "settings")?.unwrap_or_default();
    let due = words
        .iter()
        .filter(|w| !w.archived && w.due_at <= now)
        .map(|w| w.id.clone())
        .collect();
    let reviewed_today = history
        .iter()
        .filter(|r| r.at.date_naive() == now.date_naive())
        .map(|r| &r.word_id)
        .collect::<std::collections::HashSet<_>>()
        .len();
    let learned = words.iter().filter(|w| !w.archived && w.stage >= 4).count();
    Ok(Snapshot {
        words,
        due,
        history,
        preferences,
        reviewed_today,
        learned,
    })
}
// 2026-12-14：复用已有词库快照计算复习提醒，避免 snapshot() 内二次全表反序列化词条与复习历史。
pub fn reminder_from_snapshot(
    c: &Connection,
    s: &Snapshot,
    now: DateTime<Local>,
) -> Result<Option<Reminder>> {
    let p = &s.preferences;
    if !p.enabled || s.due.is_empty() {
        return Ok(None);
    }
    let time = now.format("%H:%M").to_string();
    if time < p.start || time >= p.end {
        return Ok(None);
    }
    let today = now.date_naive().to_string();
    let state: Option<ReminderState> = f::get(c, "vocab_reminders", &today)?;
    let issued_count = state.as_ref().map(|s| s.count).unwrap_or(0);
    if issued_count >= p.daily_limit
        || state.is_some_and(|s| now < s.last_at + Duration::minutes(p.interval_minutes))
    {
        return Ok(None);
    }
    let bucket = issued_count;
    Ok(Some(Reminder {
        kind: "vocabulary".into(),
        id: format!("vocab:{today}:{bucket}"),
        title: format!("有 {} 个英文可以复习了", s.due.len()),
        next_at: now,
    }))
}
// 2026-12-14：独立提醒检查先校验开关、时段与每日上限，再仅计数到期词条，不再加载全部复习历史。
pub fn reminder(c: &Connection, now: DateTime<Local>) -> Result<Option<Reminder>> {
    let p: Preferences = f::get(c, "vocab_prefs", "settings")?.unwrap_or_default();
    if !p.enabled {
        return Ok(None);
    }
    let time = now.format("%H:%M").to_string();
    if time < p.start || time >= p.end {
        return Ok(None);
    }
    let today = now.date_naive().to_string();
    let state: Option<ReminderState> = f::get(c, "vocab_reminders", &today)?;
    let issued_count = state.as_ref().map(|s| s.count).unwrap_or(0);
    if issued_count >= p.daily_limit
        || state.is_some_and(|s| now < s.last_at + Duration::minutes(p.interval_minutes))
    {
        return Ok(None);
    }
    let due_count = f::all::<Word>(c, "word")?
        .into_iter()
        .filter(|w| !w.archived && w.due_at <= now)
        .count();
    if due_count == 0 {
        return Ok(None);
    }
    let bucket = issued_count;
    Ok(Some(Reminder {
        kind: "vocabulary".into(),
        id: format!("vocab:{today}:{bucket}"),
        title: format!("有 {} 个英文可以复习了", due_count),
        next_at: now,
    }))
}
#[derive(Serialize, Deserialize)]
pub struct ReminderState {
    pub count: usize,
    pub last_at: DateTime<Local>,
}
pub fn reminder_seen(c: &Connection, now: DateTime<Local>) -> Result<()> {
    let today = now.date_naive().to_string();
    let state: Option<ReminderState> = f::get(c, "vocab_reminders", &today)?;
    let next = ReminderState {
        count: state.map(|s| s.count).unwrap_or(0) + 1,
        last_at: now,
    };
    f::put(c, "vocab_reminders", &today, &next)
}
// 2026-11-30：复习历史是间隔进度的来源，合并新备份时按最近评分恢复进度。
pub fn reconcile(c: &Connection) -> Result<()> {
    let reviews = f::all::<Review>(c, "review")?;
    for mut w in f::all::<Word>(c, "word")? {
        if let Some(r) = reviews
            .iter()
            .filter(|r| r.word_id == w.id)
            .max_by_key(|r| (r.at, &r.id))
        {
            w.stage = r.stage;
            w.due_at = r.next_at;
            f::put(c, "word", &w.id, &w)?;
        }
    }
    for r in reviews {
        if f::get::<Word>(c, "word", &r.word_id)?.is_none() {
            return Err("复习记录找不到对应词条".into());
        }
    }
    Ok(())
}
impl Store {
    pub(crate) fn save_word(
        &self,
        word_id: Option<String>,
        mut draft: Draft,
        now: DateTime<Local>,
    ) -> Result<()> {
        draft.validate()?;
        draft.text = draft.text.split_whitespace().collect::<Vec<_>>().join(" ");
        draft.meaning = draft.meaning.trim().into();
        let normalized = normalize(&draft.text);
        let words = f::all::<Word>(&self.conn, "word")?;
        let duplicate = words.iter().find(|w| w.normalized == normalized);
        if let Some(ref edit_id) = word_id {
            if duplicate.is_some_and(|w| &w.id != edit_id) {
                return Err("词库已有这个英文，请打开已有词条修改".into());
            }
        }
        let previous = if let Some(ref edit_id) = word_id {
            Some(f::get::<Word>(&self.conn, "word", edit_id)?.ok_or("词条不存在")?)
        } else {
            duplicate.cloned()
        };
        let word = if let Some(mut w) = previous {
            w.draft = draft;
            w.normalized = normalized.clone();
            w.archived = false;
            w
        } else {
            Word {
                id: normalized.clone(),
                normalized: normalized.clone(),
                draft,
                stage: 0,
                due_at: now,
                archived: false,
                created_at: now,
            }
        };
        f::put(&self.conn, "word", &word.id, &word)
    }
    pub(crate) fn import_words(&self, text: String, now: DateTime<Local>) -> Result<()> {
        if text.len() > 200_000 {
            return Err("一次最多导入 200 KB 文本".into());
        }
        let mut rows = vec![];
        for (i, line) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
            let fields: Vec<_> = line.split('\t').collect();
            if fields.len() < 2 || fields.len() > 4 {
                return Err(format!(
                    "第 {} 行请使用制表符分隔英文、释义、例句和标签",
                    i + 1
                ));
            }
            let draft = Draft {
                text: fields[0].into(),
                meaning: fields[1].into(),
                example: fields.get(2).unwrap_or(&"").to_string(),
                tag: fields.get(3).unwrap_or(&"").to_string(),
            };
            draft.validate()?;
            rows.push(draft);
        }
        if rows.is_empty() {
            return Err("请粘贴至少一行英文与释义".into());
        }
        for d in rows {
            let key = normalize(&d.text);
            if f::get::<Word>(&self.conn, "word", &key)?.is_none() {
                self.save_word(None, d, now)?;
            }
        }
        Ok(())
    }
    pub(crate) fn archive_word(&self, id: String, archived: bool) -> Result<()> {
        let mut w = f::get::<Word>(&self.conn, "word", &id)?.ok_or("词条不存在")?;
        w.archived = archived;
        f::put(&self.conn, "word", &id, &w)
    }
    pub(crate) fn review_word(
        &self,
        id: String,
        grade: String,
        now: DateTime<Local>,
    ) -> Result<()> {
        let mut w = f::get::<Word>(&self.conn, "word", &id)?.ok_or("词条不存在")?;
        if w.archived || w.due_at > now {
            return Err("这个词尚未到复习时间，请稍后再来".into());
        }
        let minutes = match grade.as_str() {
            "forget" => {
                w.stage = 0;
                10
            }
            "fuzzy" => {
                w.stage = w.stage.saturating_sub(1);
                60
            }
            "remember" => {
                w.stage = (w.stage + 1).min(5);
                [0, 1440, 4320, 10080, 20160, 43200][w.stage]
            }
            _ => return Err("请选择忘记、模糊或记住".into()),
        };
        w.due_at = now + Duration::minutes(minutes);
        let r = Review {
            id: id_fn(),
            word_id: w.id.clone(),
            grade,
            at: now,
            next_at: w.due_at,
            stage: w.stage,
        };
        f::put(&self.conn, "review", &r.id, &r)?;
        f::put(&self.conn, "word", &w.id, &w)
    }
}
fn id_fn() -> String {
    id()
}
