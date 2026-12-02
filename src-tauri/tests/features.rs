// 2026-11-30：固定计划、间隔复习及升级备份的端到端业务回归。
use chrono::{Duration, Local, TimeZone};
use lamby_lib::store::{Action, Store};
use serde_json::{json, Value};
fn now() -> chrono::DateTime<Local> {
    Local.with_ymd_and_hms(2026, 11, 30, 9, 0, 0).unwrap()
}
fn run(s: &mut Store, v: Value, t: chrono::DateTime<Local>) {
    s.dispatch(serde_json::from_value::<Action>(v).unwrap(), t)
        .unwrap();
}
fn snapshot(s: &mut Store, t: chrono::DateTime<Local>) -> Value {
    serde_json::to_value(s.snapshot(t).unwrap()).unwrap()
}
fn routine() -> Value {
    json!({"title":"更新小说","note":"每天一章","startDate":"2026-11-30","time":"09:05","weekdays":[1,2,3,4,5],"focusMinutes":30,"remind":true,"active":true})
}
#[test]
fn routine_instances_skip_history_and_future_edit() {
    let t = now();
    let mut s = Store::memory(t).unwrap();
    run(
        &mut s,
        json!({"op":"save_routine","id":null,"draft":routine()}),
        t,
    );
    let a = snapshot(&mut s, t);
    let rid = a["routines"]["plans"][0]["id"].clone();
    let tid = a["views"]["today"][0].clone();
    run(&mut s, json!({"op":"start_focus","taskId":tid}), t);
    assert_eq!(snapshot(&mut s, t)["focus"]["plannedSeconds"], 1800);
    run(&mut s, json!({"op":"stop_focus"}), t);
    run(
        &mut s,
        json!({"op":"routine_day","id":rid,"date":"2026-11-30","status":"skipped","time":"10:00"}),
        t,
    );
    assert_eq!(
        snapshot(&mut s, t)["views"]["today"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    let tomorrow = t + Duration::days(1);
    let a = snapshot(&mut s, tomorrow);
    assert_eq!(a["views"]["today"].as_array().unwrap().len(), 1);
    let mut d = routine();
    d["title"] = json!("更新两章");
    run(
        &mut s,
        json!({"op":"save_routine","id":rid,"draft":d}),
        tomorrow,
    );
    let a = snapshot(&mut s, tomorrow);
    let days = a["routines"]["days"].as_array().unwrap();
    assert!(days.iter().any(|d| d["date"] == "2026-11-30"
        && d["status"] == "skipped"
        && d["title"] == "更新小说"));
    let fri = t + Duration::days(4);
    let a = snapshot(&mut s, fri);
    assert!(a["routines"]["days"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["date"] == "2026-12-02" && d["status"] == "unrecorded"));
}
#[test]
fn vocabulary_dedup_review_grades_and_backup_merge() {
    let t = now();
    let mut s = Store::memory(t).unwrap();
    run(
        &mut s,
        json!({"op":"import_words","text":"Habit\t习惯\n habit \t习惯\nkeep going\t坚持"}),
        t,
    );
    let a = snapshot(&mut s, t);
    assert_eq!(a["vocabulary"]["words"].as_array().unwrap().len(), 2);
    let id = a["vocabulary"]["due"][0].clone();
    run(
        &mut s,
        json!({"op":"review_word","id":id,"grade":"remember"}),
        t,
    );
    assert_eq!(
        snapshot(&mut s, t)["vocabulary"]["due"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(s
        .dispatch(
            serde_json::from_value(json!({"op":"review_word","id":id,"grade":"remember"})).unwrap(),
            t
        )
        .is_err());
    let exported = s.export_backup().unwrap();
    let mut other = Store::memory(t).unwrap();
    other.import_backup(&exported, t).unwrap();
    other.import_backup(&exported, t).unwrap();
    let a = snapshot(&mut other, t);
    assert_eq!(a["vocabulary"]["words"].as_array().unwrap().len(), 2);
    assert_eq!(a["vocabulary"]["history"].as_array().unwrap().len(), 1);
    let later = t + Duration::days(1);
    run(
        &mut other,
        json!({"op":"review_word","id":id,"grade":"forget"}),
        later,
    );
    let a = snapshot(&mut other, later);
    let w = a["vocabulary"]["words"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["id"] == id)
        .unwrap();
    assert_eq!(w["stage"], 0);
}
#[test]
fn invalid_batch_is_atomic_and_reminders_wait_for_focus() {
    let t = now();
    let mut s = Store::memory(t).unwrap();
    assert!(s
        .dispatch(
            serde_json::from_value(json!({"op":"import_words","text":"valid\t有效\ninvalid row"}))
                .unwrap(),
            t
        )
        .is_err());
    assert_eq!(
        snapshot(&mut s, t)["vocabulary"]["words"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    run(
        &mut s,
        json!({"op":"save_routine","id":null,"draft":routine()}),
        t,
    );
    let id = snapshot(&mut s, t)["views"]["today"][0].clone();
    run(&mut s, json!({"op":"start_focus","taskId":id}), t);
    assert!(snapshot(&mut s, t + Duration::minutes(5))["reminder"].is_null());
    run(&mut s, json!({"op":"stop_focus"}), t + Duration::minutes(6));
    assert_eq!(
        snapshot(&mut s, t + Duration::minutes(6))["reminder"]["kind"],
        "routine"
    );
    run(
        &mut s,
        json!({"op":"dismiss_reminder","snooze":false}),
        t + Duration::minutes(6),
    );
    assert!(snapshot(&mut s, t + Duration::minutes(7))["reminder"].is_null());
}
// 2026-11-30：覆盖提醒稍后与每日上限，防止多个提醒挤在一起。
#[test]
fn review_snooze_daily_limit_and_latest_backup_progress() {
    let t = now();
    let mut s = Store::memory(t).unwrap();
    run(&mut s, json!({"op":"import_words","text":"habit\t习惯"}), t);
    let old = s.export_backup().unwrap();
    let mut other = Store::memory(t).unwrap();
    other.import_backup(&old, t).unwrap();
    assert_eq!(snapshot(&mut s, t)["reminder"]["kind"], "vocabulary");
    run(&mut s, json!({"op":"dismiss_reminder","snooze":true}), t);
    assert!(snapshot(&mut s, t + Duration::minutes(9))["reminder"].is_null());
    assert_eq!(
        snapshot(&mut s, t + Duration::minutes(10))["reminder"]["kind"],
        "vocabulary"
    );
    run(
        &mut s,
        json!({"op":"dismiss_reminder","snooze":false}),
        t + Duration::minutes(10),
    );
    assert!(snapshot(&mut s, t + Duration::minutes(11))["reminder"].is_null());
    run(
        &mut s,
        json!({"op":"review_word","id":"habit","grade":"remember"}),
        t + Duration::minutes(12),
    );
    other
        .import_backup(&s.export_backup().unwrap(), t + Duration::minutes(12))
        .unwrap();
    assert!(
        snapshot(&mut other, t + Duration::minutes(12))["vocabulary"]["due"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let prefs = json!({"enabled":true,"intervalMinutes":10,"start":"09:00","end":"21:00","dailyLimit":1,"batchSize":5});
    run(
        &mut other,
        json!({"op":"save_review_preferences","preferences":prefs}),
        t + Duration::minutes(12),
    );
    let later = t + Duration::days(1) + Duration::minutes(13);
    assert_eq!(
        snapshot(&mut other, later)["reminder"]["kind"],
        "vocabulary"
    );
    run(
        &mut other,
        json!({"op":"dismiss_reminder","snooze":false}),
        later,
    );
    assert!(snapshot(&mut other, later + Duration::hours(2))["reminder"].is_null());
}
#[test]
fn pause_preserves_day_and_new_weekdays_apply_tomorrow() {
    let t = now();
    let mut s = Store::memory(t).unwrap();
    run(
        &mut s,
        json!({"op":"save_routine","id":null,"draft":routine()}),
        t,
    );
    let a = snapshot(&mut s, t);
    let rid = a["routines"]["plans"][0]["id"].clone();
    let mut d = routine();
    d["active"] = json!(false);
    run(&mut s, json!({"op":"save_routine","id":rid,"draft":d}), t);
    assert_eq!(
        snapshot(&mut s, t)["routines"]["days"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["date"] == "2026-11-30")
            .count(),
        1
    );
    assert_eq!(
        snapshot(&mut s, t + Duration::days(1))["views"]["today"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
}
#[test]
fn migration_keeps_old_database_and_creates_recoverable_backup() {
    let dir = std::env::temp_dir().join(format!("lamby-migration-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("lamby.sqlite3");
    {
        let c = rusqlite::Connection::open(&path).unwrap();
        c.execute_batch(include_str!("../migrations/001_initial.sql"))
            .unwrap();
        c.execute("INSERT INTO tasks(id,title,important,created_at) VALUES('old','原来的待办',0,'2026-11-30T09:00:00+08:00')",[]).unwrap();
    }
    let mut s = Store::open(&path, now()).unwrap();
    assert_eq!(s.snapshot(now()).unwrap().tasks.len(), 1);
    let backup = std::fs::read_dir(dir.join("backups"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let c = rusqlite::Connection::open(backup).unwrap();
    assert_eq!(
        c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        c.query_row("SELECT title FROM tasks WHERE id='old'", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "原来的待办"
    );
    let mut backup: Value = serde_json::from_str(&s.export_backup().unwrap()).unwrap();
    backup["version"] = json!(1);
    backup.as_object_mut().unwrap().remove("features");
    let mut target = Store::memory(now()).unwrap();
    target.import_backup(&backup.to_string(), now()).unwrap();
    assert_eq!(target.snapshot(now()).unwrap().tasks.len(), 1);
}
// 2026-11-30：修改英文拼写仍保留词条编号和复习历史，归档可恢复。
#[test]
fn word_edit_archive_restore_and_renamed_backup_dedup() {
    let t = now();
    let mut s = Store::memory(t).unwrap();
    run(
        &mut s,
        json!({"op":"import_words","text":"habitt\t习惯"}),
        t,
    );
    run(
        &mut s,
        json!({"op":"review_word","id":"habitt","grade":"remember"}),
        t,
    );
    run(
        &mut s,
        json!({"op":"save_word","id":"habitt","draft":{"text":"habit","meaning":"习惯","example":"","tag":""}}),
        t,
    );
    let a = snapshot(&mut s, t);
    assert_eq!(a["vocabulary"]["words"][0]["id"], "habitt");
    assert_eq!(a["vocabulary"]["words"][0]["stage"], 1);
    run(
        &mut s,
        json!({"op":"archive_word","id":"habitt","archived":true}),
        t,
    );
    assert_eq!(
        snapshot(&mut s, t)["vocabulary"]["words"][0]["archived"],
        true
    );
    run(
        &mut s,
        json!({"op":"archive_word","id":"habitt","archived":false}),
        t,
    );
    assert_eq!(
        snapshot(&mut s, t)["vocabulary"]["words"][0]["archived"],
        false
    );
    let mut other = Store::memory(t).unwrap();
    run(
        &mut other,
        json!({"op":"import_words","text":"habit\t习惯"}),
        t,
    );
    other.import_backup(&s.export_backup().unwrap(), t).unwrap();
    let a = snapshot(&mut other, t);
    assert_eq!(a["vocabulary"]["words"].as_array().unwrap().len(), 1);
    assert_eq!(a["vocabulary"]["words"][0]["stage"], 1);
    assert_eq!(a["vocabulary"]["history"][0]["wordId"], "habit");
}
