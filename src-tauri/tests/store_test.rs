// 2026-11-30：在实现前定义持久化、日期、重复、计时与提醒的可观测行为。
use chrono::{Duration, Local, TimeZone};
use lamby_lib::store::{Action, Store, TaskDraft};
fn now() -> chrono::DateTime<Local> {
    Local.with_ymd_and_hms(2026, 11, 30, 10, 0, 0).unwrap()
}
fn draft(title: &str, date: Option<&str>, repeat: &str) -> TaskDraft {
    TaskDraft {
        title: title.into(),
        planned_date: date.map(str::to_owned),
        important: false,
        note: String::new(),
        repeat_rule: repeat.into(),
        focus_minutes: None,
        break_minutes: None,
        focus_end_action: None,
        calendar: None,
        lunar_month: None,
        lunar_day: None,
        remind_days_before: None,
        remind_time: None,
    }
}
fn create(s: &mut Store, title: &str, date: Option<&str>) -> String {
    s.dispatch(
        Action::CreateTask {
            draft: draft(title, date, "none"),
        },
        now(),
    )
    .unwrap();
    s.snapshot(now())
        .unwrap()
        .tasks
        .iter()
        .find(|t| t.title == title)
        .unwrap()
        .id
        .clone()
}
#[test]
fn dates_and_inbox_are_filtered_by_backend() {
    let mut s = Store::memory(now()).unwrap();
    let today = create(&mut s, "今天", Some("2026-11-30"));
    let later = create(&mut s, "周内", Some("2026-12-02"));
    let next_week = create(&mut s, "下周任务", Some("2026-12-10"));
    let inbox = create(&mut s, "以后", None);
    let old = create(&mut s, "此前", Some("2026-11-29"));
    let v = s.snapshot(now()).unwrap().views;
    assert!(v.today.contains(&today) && v.today.contains(&old));
    assert!(!v.today.contains(&later) && !v.today.contains(&inbox));
    assert!(v.week.contains(&later) && !v.week.contains(&next_week));
    // 2026-12-01：本周之后的普通任务归入待安排，不混入节日与纪念；到对应周和当天自动流转。
    assert_eq!(v.inbox, vec![inbox, next_week.clone()]);
    assert!(v.upcoming.is_empty());

    let in_next_week = Local.with_ymd_and_hms(2026, 12, 7, 10, 0, 0).unwrap();
    let v_next = s.snapshot(in_next_week).unwrap().views;
    assert!(v_next.week.contains(&next_week));
    assert!(!v_next.inbox.contains(&next_week));

    let on_target_day = Local.with_ymd_and_hms(2026, 12, 10, 10, 0, 0).unwrap();
    let v_day = s.snapshot(on_target_day).unwrap().views;
    assert!(v_day.today.contains(&next_week));
}
#[test]
fn title_is_validated_and_completion_can_be_undone() {
    let mut s = Store::memory(now()).unwrap();
    assert!(s
        .dispatch(
            Action::CreateTask {
                draft: draft("  ", None, "none")
            },
            now()
        )
        .is_err());
    let id = create(&mut s, "<img onerror=alert(1)>", Some("2026-11-30"));
    s.dispatch(Action::ToggleTask { id: id.clone() }, now())
        .unwrap();
    assert_eq!(s.snapshot(now()).unwrap().stats.completed_tasks, 1);
    s.dispatch(Action::ToggleTask { id }, now()).unwrap();
    assert_eq!(s.snapshot(now()).unwrap().stats.completed_tasks, 0);
}
#[test]
fn recurrence_is_idempotent_and_skips_missed_days() {
    let mut s = Store::memory(now()).unwrap();
    s.dispatch(
        Action::CreateTask {
            draft: draft("每天", Some("2026-11-30"), "daily"),
        },
        now(),
    )
    .unwrap();
    let next = now() + Duration::days(3);
    s.tick(next).unwrap();
    s.tick(next).unwrap();
    let tasks = s.snapshot(next).unwrap().tasks;
    assert_eq!(tasks.len(), 2);
    assert!(tasks
        .iter()
        .any(|t| t.planned_date.as_deref() == Some("2026-12-03")));
}
#[test]
fn focus_pauses_without_counting_paused_or_sleep_time() {
    let mut s = Store::memory(now()).unwrap();
    let id = create(&mut s, "工作", Some("2026-11-30"));
    s.dispatch(Action::StartFocus { task_id: id }, now())
        .unwrap();
    s.tick(now() + Duration::seconds(2)).unwrap();
    s.dispatch(Action::PauseFocus, now() + Duration::seconds(2))
        .unwrap();
    s.tick(now() + Duration::minutes(20)).unwrap();
    assert_eq!(s.snapshot(now()).unwrap().focus.unwrap().elapsed_seconds, 2);
    s.dispatch(Action::ResumeFocus, now() + Duration::minutes(20))
        .unwrap();
    s.tick(now() + Duration::minutes(40)).unwrap();
    let f = s.snapshot(now()).unwrap().focus.unwrap();
    assert_eq!(f.phase, "paused");
    assert_eq!(f.elapsed_seconds, 2);
    assert!(f.interrupted);
}
#[test]
fn one_focus_at_a_time_and_partial_sessions_are_recorded_once() {
    let mut s = Store::memory(now()).unwrap();
    let id = create(&mut s, "工作", Some("2026-11-30"));
    s.dispatch(
        Action::StartFocus {
            task_id: id.clone(),
        },
        now(),
    )
    .unwrap();
    assert!(s
        .dispatch(Action::StartFocus { task_id: id }, now())
        .is_err());
    s.tick(now() + Duration::seconds(3)).unwrap();
    s.dispatch(Action::StopFocus, now() + Duration::seconds(3))
        .unwrap();
    s.dispatch(Action::StopFocus, now() + Duration::seconds(4))
        .unwrap();
    assert_eq!(s.snapshot(now()).unwrap().stats.focus_seconds, 3);
}
#[test]
fn water_snooze_reschedules_without_stacking() {
    let mut s = Store::memory(now()).unwrap();
    let at = now() + Duration::minutes(45);
    for m in 1..=45 {
        s.tick(now() + Duration::minutes(m)).unwrap();
    }
    assert!(s.snapshot(at).unwrap().hydration.pending);
    s.dispatch(Action::SnoozeDrink, at).unwrap();
    assert!(!s.snapshot(at).unwrap().hydration.pending);
    for m in 1..=9 {
        s.tick(at + Duration::minutes(m)).unwrap();
    }
    assert!(!s.snapshot(at).unwrap().hydration.pending);
    s.tick(at + Duration::minutes(10)).unwrap();
    assert!(s.snapshot(at).unwrap().hydration.pending);
    s.dispatch(Action::ConfirmDrink, at + Duration::minutes(10))
        .unwrap();
    assert_eq!(s.snapshot(at).unwrap().stats.water_count, 1);
}
#[test]
fn settings_skin_does_not_change_task_data_and_backup_roundtrips() {
    let mut s = Store::memory(now()).unwrap();
    create(&mut s, "保留", None);
    let mut settings = s.snapshot(now()).unwrap().settings;
    settings.skin = "pixel".into();
    s.dispatch(Action::SaveSettings { settings }, now())
        .unwrap();
    let backup = s.export_backup().unwrap();
    let mut restored = Store::memory(now()).unwrap();
    restored.import_backup(&backup, now()).unwrap();
    restored.import_backup(&backup, now()).unwrap();
    assert_eq!(restored.snapshot(now()).unwrap().tasks.len(), 1);
    assert_eq!(s.snapshot(now()).unwrap().settings.skin, "pixel");
}
#[test]
fn restart_preserves_tasks_and_recovers_focus_as_paused() {
    let path = std::env::temp_dir().join(format!("lamby-test-{}.sqlite3", uuid::Uuid::new_v4()));
    let mut s = Store::open(&path, now()).unwrap();
    let id = create(&mut s, "重启", None);
    s.dispatch(Action::StartFocus { task_id: id }, now())
        .unwrap();
    s.tick(now() + Duration::seconds(2)).unwrap();
    drop(s);
    let mut reopened = Store::open(&path, now() + Duration::hours(1)).unwrap();
    let snapshot = reopened.snapshot(now() + Duration::hours(1)).unwrap();
    assert_eq!(snapshot.tasks.len(), 1);
    assert_eq!(snapshot.focus.unwrap().phase, "paused");
}
#[test]
fn focus_history_is_split_by_day_without_resetting_timer() {
    let start = Local.with_ymd_and_hms(2026, 11, 30, 23, 59, 57).unwrap();
    let mut s = Store::memory(start).unwrap();
    s.dispatch(
        Action::CreateTask {
            draft: draft("跨天", Some("2026-11-30"), "none"),
        },
        start,
    )
    .unwrap();
    let id = s.snapshot(start).unwrap().tasks[0].id.clone();
    s.dispatch(Action::StartFocus { task_id: id }, start)
        .unwrap();
    for second in 1..=5 {
        s.tick(start + Duration::seconds(second)).unwrap();
    }
    let v = s.snapshot(start + Duration::seconds(5)).unwrap();
    assert_eq!(v.focus.unwrap().elapsed_seconds, 5);
    assert_eq!(v.stats.focus_seconds, 3);
    assert_eq!(v.tasks[0].focus_seconds, 5);
}
#[test]
fn invalid_settings_do_not_change_skin_or_reminder_interval() {
    let mut s = Store::memory(now()).unwrap();
    let original = s.snapshot(now()).unwrap().settings;
    let mut settings = original.clone();
    settings.skin = "pixel".into();
    settings.hydration_interval_minutes = 0;
    assert!(s
        .dispatch(Action::SaveSettings { settings }, now())
        .is_err());
    let v = s.snapshot(now()).unwrap();
    assert_eq!(v.settings.skin, original.skin);
    assert_eq!(v.settings.hydration_interval_minutes, 45);
}
#[test]
fn weekdays_recurrence_does_not_create_weekend_tasks() {
    let mut s = Store::memory(now()).unwrap();
    s.dispatch(
        Action::CreateTask {
            draft: draft("工作日", Some("2026-11-30"), "weekdays"),
        },
        now(),
    )
    .unwrap();
    let saturday = now() + Duration::days(5);
    s.tick(saturday).unwrap();
    assert_eq!(s.snapshot(saturday).unwrap().tasks.len(), 1);
}
#[test]
fn natural_focus_completion_records_once_and_does_not_complete_task() {
    let mut s = Store::memory(now()).unwrap();
    let id = create(&mut s, "一分钟", Some("2026-11-30"));
    let mut settings = s.snapshot(now()).unwrap().settings;
    settings.focus_minutes = 1;
    s.dispatch(Action::SaveSettings { settings }, now())
        .unwrap();
    s.dispatch(Action::StartFocus { task_id: id }, now())
        .unwrap();
    for second in 1..=65 {
        s.tick(now() + Duration::seconds(second)).unwrap();
    }
    let v = s.snapshot(now()).unwrap();
    assert_eq!(v.focus.unwrap().phase, "finished");
    assert_eq!(v.stats.focus_seconds, 60);
    assert_eq!(v.stats.completed_tasks, 0);
}
#[test]
fn failed_repeat_edit_rolls_back_template_and_task_together() {
    let mut s = Store::memory(now()).unwrap();
    s.dispatch(
        Action::CreateTask {
            draft: draft("重复", Some("2026-11-30"), "daily"),
        },
        now(),
    )
    .unwrap();
    let first = s.snapshot(now()).unwrap().tasks[0].id.clone();
    let next = now() + Duration::days(1);
    s.tick(next).unwrap();
    assert!(s
        .dispatch(
            Action::UpdateTask {
                id: first,
                draft: draft("不应保存", Some("2026-12-01"), "daily")
            },
            next
        )
        .is_err());
    s.tick(next + Duration::days(1)).unwrap();
    assert!(s
        .snapshot(next + Duration::days(1))
        .unwrap()
        .tasks
        .iter()
        .all(|t| t.title == "重复"));
}
#[test]
fn merging_partial_focus_backups_keeps_the_longest_record() {
    let mut s = Store::memory(now()).unwrap();
    let id = create(&mut s, "备份中的进行中专注", Some("2026-11-30"));
    s.dispatch(Action::StartFocus { task_id: id }, now())
        .unwrap();
    s.tick(now() + Duration::seconds(2)).unwrap();
    let a = s.export_backup().unwrap();
    s.tick(now() + Duration::seconds(4)).unwrap();
    let b = s.export_backup().unwrap();
    let mut restored = Store::memory(now()).unwrap();
    restored.import_backup(&a, now()).unwrap();
    restored.import_backup(&b, now()).unwrap();
    assert_eq!(restored.snapshot(now()).unwrap().stats.focus_seconds, 4);
}
#[test]
fn frontend_camelcase_command_contract_is_supported() {
    let mut s = Store::memory(now()).unwrap();
    let action:Action=serde_json::from_value(serde_json::json!({"op":"create_task","draft":{"title":"前端提交","plannedDate":"2026-11-30","important":true,"note":"备注","repeatRule":"none"}})).unwrap();
    s.dispatch(action, now()).unwrap();
    let snapshot = s.snapshot(now()).unwrap();
    let task_id = snapshot.tasks[0].id.clone();
    let start: Action =
        serde_json::from_value(serde_json::json!({"op":"start_focus","taskId":task_id})).unwrap();
    s.dispatch(start, now()).unwrap();
    let value = serde_json::to_value(s.snapshot(now()).unwrap()).unwrap();
    assert_eq!(value["tasks"][0]["plannedDate"], "2026-11-30");
    assert_eq!(value["settings"]["compactMode"], "pet");
    assert_eq!(value["focus"]["plannedSeconds"], 1500);
}
#[test]
fn archived_tasks_can_be_restored_without_losing_history() {
    let mut s = Store::memory(now()).unwrap();
    let id = create(&mut s, "可以恢复", Some("2026-11-30"));
    s.dispatch(Action::ArchiveTask { id: id.clone() }, now())
        .unwrap();
    let v = s.snapshot(now()).unwrap();
    assert!(v.tasks.is_empty());
    assert_eq!(v.archived_tasks.len(), 1);
    s.dispatch(Action::RestoreTask { id }, now()).unwrap();
    let v = s.snapshot(now()).unwrap();
    assert_eq!(v.tasks[0].title, "可以恢复");
    assert!(v.archived_tasks.is_empty());
}
#[test]
fn fractional_ticks_do_not_lose_elapsed_time() {
    let mut s = Store::memory(now()).unwrap();
    let id = create(&mut s, "计时精度", None);
    s.dispatch(Action::StartFocus { task_id: id }, now())
        .unwrap();
    for tick in 1..=10 {
        s.tick(now() + Duration::milliseconds(tick * 150)).unwrap();
    }
    assert_eq!(s.snapshot(now()).unwrap().focus.unwrap().elapsed_seconds, 1);
}
#[test]
fn invalid_backup_dates_are_rejected_before_import() {
    let mut s = Store::memory(now()).unwrap();
    create(&mut s, "有效日期", None);
    let mut value: serde_json::Value = serde_json::from_str(&s.export_backup().unwrap()).unwrap();
    value["tasks"][0]["completedDate"] = serde_json::json!("不是日期");
    let mut target = Store::memory(now()).unwrap();
    assert!(target.import_backup(&value.to_string(), now()).is_err());
    assert!(target.snapshot(now()).unwrap().tasks.is_empty());
}
#[test]
fn restart_next_day_keeps_yesterdays_focus_out_of_today() {
    let path =
        std::env::temp_dir().join(format!("lamby-cross-day-{}.sqlite3", uuid::Uuid::new_v4()));
    let mut s = Store::open(&path, now()).unwrap();
    let id = create(&mut s, "隔天重启", None);
    s.dispatch(Action::StartFocus { task_id: id }, now())
        .unwrap();
    s.tick(now() + Duration::seconds(3)).unwrap();
    drop(s);
    let mut reopened = Store::open(&path, now() + Duration::days(1)).unwrap();
    let v = reopened.snapshot(now() + Duration::days(1)).unwrap();
    assert_eq!(v.stats.focus_seconds, 0);
    assert_eq!(v.tasks[0].focus_seconds, 3);
    assert_eq!(v.focus.unwrap().phase, "paused");
}
#[test]
fn empty_and_stopped_focus_states_can_restart() {
    let path = std::env::temp_dir().join(format!(
        "lamby-empty-restart-{}.sqlite3",
        uuid::Uuid::new_v4()
    ));
    let s = Store::open(&path, now()).unwrap();
    drop(s);
    let mut s = Store::open(&path, now()).unwrap();
    assert!(s.snapshot(now()).unwrap().focus.is_none());
    let id = create(&mut s, "结束后重启", None);
    s.dispatch(Action::StartFocus { task_id: id }, now())
        .unwrap();
    s.dispatch(Action::StopFocus, now() + Duration::seconds(2))
        .unwrap();
    drop(s);
    let mut s = Store::open(&path, now() + Duration::seconds(3)).unwrap();
    assert!(s.snapshot(now()).unwrap().focus.is_none());
    assert_eq!(s.snapshot(now()).unwrap().stats.focus_seconds, 2);
}
#[test]
fn completing_active_task_stops_and_records_focus() {
    let mut s = Store::memory(now()).unwrap();
    let id = create(&mut s, "做完就停", None);
    s.dispatch(
        Action::StartFocus {
            task_id: id.clone(),
        },
        now(),
    )
    .unwrap();
    s.dispatch(Action::ToggleTask { id }, now() + Duration::seconds(3))
        .unwrap();
    let v = s.snapshot(now()).unwrap();
    assert!(v.focus.is_none());
    assert_eq!(v.stats.focus_seconds, 3);
    assert_eq!(v.stats.completed_tasks, 1);
}

// 2026-12-01：专注结束强制策略（none/overlay/lock_screen）校验、10 秒倒数、延后 5 分钟与立即/跳过行为测试。
#[test]
fn focus_end_action_validates_and_runs_ten_second_countdown() {
    let mut s = Store::memory(now()).unwrap();
    let mut bad = s.settings.clone();
    bad.focus_end_action = "invalid".into();
    assert!(s.dispatch(Action::SaveSettings { settings: bad }, now()).is_err());

    // 1. lock_screen 模式：专注结束进入 10s 预告，倒数完毕触发 lock_screen。
    let mut lock_cfg = s.settings.clone();
    lock_cfg.focus_minutes = 1;
    lock_cfg.focus_end_action = "lock_screen".into();
    s.dispatch(Action::SaveSettings { settings: lock_cfg }, now())
        .unwrap();
    let tid = create(&mut s, "锁屏专注", None);
    s.dispatch(Action::StartFocus { task_id: tid.clone() }, now())
        .unwrap();
    for sec in 1..=60 {
        let ev = s.tick(now() + Duration::seconds(sec)).unwrap();
        if sec == 60 {
            assert!(ev.focus_finished);
            assert!(!ev.lock_screen);
        }
    }
    let prompt = s.snapshot(now() + Duration::seconds(60)).unwrap().focus_end_prompt.unwrap();
    assert_eq!(prompt.mode, "lock_screen");
    assert_eq!(prompt.remaining_seconds, 10);

    let mut locked = false;
    for sec in 61..=70 {
        let ev = s.tick(now() + Duration::seconds(sec)).unwrap();
        if sec < 70 {
            assert!(!ev.lock_screen);
        } else {
            locked = ev.lock_screen;
        }
    }
    assert!(locked);
    assert!(s.snapshot(now() + Duration::seconds(70)).unwrap().focus_end_prompt.is_none());

    // 2. overlay 模式：倒数完毕自动开始 break 并触发 open_break_overlay，休息结束触发 break_finished。
    let t0 = now() + Duration::seconds(80);
    let mut overlay_cfg = s.settings.clone();
    overlay_cfg.focus_minutes = 1;
    overlay_cfg.break_minutes = 1;
    overlay_cfg.focus_end_action = "overlay".into();
    s.dispatch(Action::SaveSettings { settings: overlay_cfg }, t0)
        .unwrap();
    s.dispatch(Action::StartFocus { task_id: tid.clone() }, t0)
        .unwrap();
    for sec in 1..=60 {
        s.tick(t0 + Duration::seconds(sec)).unwrap();
    }
    let mut opened = false;
    for sec in 61..=70 {
        let ev = s.tick(t0 + Duration::seconds(sec)).unwrap();
        if ev.open_break_overlay {
            opened = true;
        }
    }
    assert!(opened);
    let snap = s.snapshot(t0 + Duration::seconds(70)).unwrap();
    assert_eq!(snap.focus.as_ref().unwrap().kind, "break");
    assert_eq!(snap.focus.as_ref().unwrap().phase, "running");

    let mut break_done = false;
    for sec in 71..=130 {
        let ev = s.tick(t0 + Duration::seconds(sec)).unwrap();
        if ev.break_finished {
            break_done = true;
        }
    }
    assert!(break_done);

    // 3. 预告期点击延后 5 分钟、跳过或立即触发。
    let t1 = t0 + Duration::seconds(140);
    s.dispatch(Action::StartFocus { task_id: tid }, t1).unwrap();
    for sec in 1..=60 {
        s.tick(t1 + Duration::seconds(sec)).unwrap();
    }
    assert!(s.snapshot(t1 + Duration::seconds(60)).unwrap().focus_end_prompt.is_some());
    s.dispatch(Action::ExtendFocus { minutes: 5 }, t1 + Duration::seconds(62))
        .unwrap();
    let after_extend = s.snapshot(t1 + Duration::seconds(62)).unwrap();
    assert!(after_extend.focus_end_prompt.is_none());
    assert_eq!(after_extend.focus.as_ref().unwrap().planned_seconds, 300);
    assert_eq!(after_extend.focus.as_ref().unwrap().phase, "running");

    // 延后结束再测 TriggerFocusEndNow 与 DismissFocusEndPrompt。
    for sec in 1..=300 {
        s.tick(t1 + Duration::seconds(62 + sec)).unwrap();
    }
    assert!(s.snapshot(t1 + Duration::seconds(362)).unwrap().focus_end_prompt.is_some());
    s.dispatch(Action::TriggerFocusEndNow, t1 + Duration::seconds(362))
        .unwrap();
    assert_eq!(s.take_focus_end_trigger().as_deref(), Some("overlay"));
    assert_eq!(s.snapshot(t1 + Duration::seconds(362)).unwrap().focus.unwrap().kind, "break");
}

// 2026-12-01：任务单独专注时长覆盖全局默认设置，并随备份完整恢复。
#[test]
fn per_task_focus_minutes_overrides_default_and_roundtrips_backup() {
    let mut s = Store::memory(now()).unwrap();
    let mut d = draft("深度架构设计", Some("2026-11-30"), "none");
    d.focus_minutes = Some(45);
    s.dispatch(Action::CreateTask { draft: d }, now()).unwrap();
    let tid = s.snapshot(now()).unwrap().tasks[0].id.clone();

    s.dispatch(Action::StartFocus { task_id: tid.clone() }, now())
        .unwrap();
    assert_eq!(
        s.snapshot(now()).unwrap().focus.unwrap().planned_seconds,
        45 * 60
    );
    s.dispatch(Action::StopFocus, now() + Duration::seconds(1))
        .unwrap();

    let backup = s.export_backup().unwrap();
    let mut restored = Store::memory(now()).unwrap();
    restored.import_backup(&backup, now()).unwrap();
    let task = restored
        .snapshot(now())
        .unwrap()
        .tasks
        .into_iter()
        .find(|t| t.id == tid)
        .unwrap();
    assert_eq!(task.focus_minutes, Some(45));
}

// 2026-12-01：每年纪念日支持前一天 17:00 提前提醒、跨年提醒、闰年 2/29 兼容与次年自动循环。
#[test]
fn yearly_anniversary_reminds_one_day_before_at_17_00_every_year() {
    let mut s = Store::memory(now()).unwrap();
    let mut ann = draft("结婚纪念日", Some("2026-12-02"), "yearly");
    ann.remind_days_before = Some(1);
    ann.remind_time = Some("17:00".into());
    s.dispatch(Action::CreateTask { draft: ann }, now()).unwrap();

    let snap_init = s.snapshot(now()).unwrap();
    let tid = snap_init.tasks[0].id.clone();
    assert!(snap_init.views.upcoming.contains(&tid));
    // 2026-12-02：纪念日仅展示在「节日与纪念」，即使落在本周或当天也不混入今天/本周普通待办。
    assert!(!snap_init.views.today.contains(&tid));
    assert!(!snap_init.views.week.contains(&tid));
    assert!(snap_init.routines.plans.is_empty());

    // 2026-12-01 16:59 尚未到 17:00，不提醒。
    let before = Local.with_ymd_and_hms(2026, 12, 1, 16, 59, 0).unwrap();
    assert!(s.snapshot(before).unwrap().reminder.is_none());

    // 2026-12-01 17:00 准时触发提前 1 天提醒；即使晚到 20:30 才开电脑也能收到。
    let at_five = Local.with_ymd_and_hms(2026, 12, 1, 17, 0, 0).unwrap();
    let r = s.snapshot(at_five).unwrap().reminder.unwrap();
    assert_eq!(r.title, "明天是：结婚纪念日（12-02）");
    assert_eq!(r.kind, "task_upcoming");

    let evening = Local.with_ymd_and_hms(2026, 12, 1, 20, 30, 0).unwrap();
    assert_eq!(
        s.snapshot(evening).unwrap().reminder.unwrap().title,
        "明天是：结婚纪念日（12-02）"
    );

    // 点掉 2026 年的提醒后当年不再重复，但 2027-12-01 17:00 仍会自动提醒。
    s.dispatch(Action::DismissReminder { snooze: false }, evening)
        .unwrap();
    assert!(s.snapshot(evening).unwrap().reminder.is_none());

    let next_year = Local.with_ymd_and_hms(2027, 12, 1, 17, 0, 0).unwrap();
    let r2 = s.snapshot(next_year).unwrap().reminder.unwrap();
    assert_eq!(r2.title, "明天是：结婚纪念日（12-02）");

    // 跨年纪念日（1 月 1 日）在 12 月 31 日 17:00 触发。
    let mut new_year = draft("元旦纪念", Some("2027-01-01"), "yearly");
    new_year.remind_days_before = Some(1);
    new_year.remind_time = Some("17:00".into());
    s.dispatch(Action::CreateTask { draft: new_year }, now())
        .unwrap();
    let nye = Local.with_ymd_and_hms(2026, 12, 31, 17, 0, 0).unwrap();
    assert_eq!(
        s.snapshot(nye).unwrap().reminder.unwrap().title,
        "明天是：元旦纪念（01-01）"
    );

    // 当天提醒的纪念日也标记为 task_upcoming，不混入普通待办且点击提醒直达「节日与纪念」。
    let mut same_day = draft("当日纪念", Some("2026-12-02"), "yearly");
    same_day.remind_days_before = Some(0);
    same_day.remind_time = Some("09:00".into());
    s.dispatch(Action::CreateTask { draft: same_day }, now())
        .unwrap();
    let on_day_remind = Local.with_ymd_and_hms(2026, 12, 2, 9, 30, 0).unwrap();
    let snap_remind = s.snapshot(on_day_remind).unwrap();
    let r_today = snap_remind.reminder.unwrap();
    assert_eq!(r_today.title, "今天是：当日纪念");
    assert_eq!(r_today.kind, "task_upcoming");
    assert!(snap_remind.views.today.is_empty());
    assert!(snap_remind.views.week.is_empty());

    // 纪念日当天仍仅出现在「节日与纪念」，不混入今天/本周普通待办；勾选完成后自动顺延到下一年。
    let on_day = Local.with_ymd_and_hms(2026, 12, 2, 10, 0, 0).unwrap();
    let snap_on_day = s.snapshot(on_day).unwrap();
    assert!(snap_on_day.views.upcoming.contains(&tid));
    assert!(!snap_on_day.views.today.contains(&tid));
    assert!(!snap_on_day.views.week.contains(&tid));
    s.dispatch(Action::ToggleTask { id: tid.clone() }, on_day)
        .unwrap();
    let updated = s
        .snapshot(on_day)
        .unwrap()
        .tasks
        .into_iter()
        .find(|t| t.id == tid)
        .unwrap();
    assert_eq!(updated.planned_date.as_deref(), Some("2027-12-02"));
    assert!(updated.completed_at.is_none());
}

// 2026-12-01：任务级专注结束动作覆盖全局默认，且 10 秒倒数在亚秒级调度抖动下仍准确触发锁屏。
#[test]
fn per_task_focus_end_action_overrides_global_and_handles_subsecond_ticks() {
    let mut s = Store::memory(now()).unwrap();
    // 全局默认是 none，任务显式设为 1 分钟 + 强制锁屏。
    assert_eq!(s.settings.focus_end_action, "none");
    let mut d = draft("冲刺专注", Some("2026-11-30"), "none");
    d.focus_minutes = Some(1);
    d.focus_end_action = Some("lock_screen".into());
    s.dispatch(Action::CreateTask { draft: d }, now()).unwrap();
    let tid = s.snapshot(now()).unwrap().tasks[0].id.clone();

    s.dispatch(Action::StartFocus { task_id: tid.clone() }, now())
        .unwrap();
    for sec in 1..=60 {
        s.tick(now() + Duration::seconds(sec)).unwrap();
    }
    let snap = s.snapshot(now() + Duration::seconds(60)).unwrap();
    let prompt = snap.focus_end_prompt.as_ref().unwrap();
    assert_eq!(prompt.mode, "lock_screen");
    assert_eq!(prompt.remaining_seconds, 10);

    // 模拟 950ms 亚秒抖动 tick，11 次 950ms = 10450ms，必须准确触发锁屏而不停滞。
    let mut cur = now() + Duration::seconds(60);
    let mut locked = false;
    for _ in 0..12 {
        cur += Duration::milliseconds(950);
        if s.tick(cur).unwrap().lock_screen {
            locked = true;
            break;
        }
    }
    assert!(locked);

    // 备份导入后任务级专注结束方式不丢失。
    let backup = s.export_backup().unwrap();
    let mut restored = Store::memory(now()).unwrap();
    restored.import_backup(&backup, now()).unwrap();
    let task = restored
        .snapshot(now())
        .unwrap()
        .tasks
        .into_iter()
        .find(|t| t.id == tid)
        .unwrap();
    assert_eq!(task.focus_end_action.as_deref(), Some("lock_screen"));
}

// 2026-12-01：任务单独休息时长优先于全局默认休息时长（全屏遮罩自动触发与手动开始休息均生效）。
#[test]
fn per_task_break_minutes_overrides_global_default_for_overlay_and_manual_break() {
    let mut s = Store::memory(now()).unwrap();
    assert_eq!(s.settings.break_minutes, 5);
    let mut d = draft("深度评审", Some("2026-11-30"), "none");
    d.focus_minutes = Some(1);
    d.break_minutes = Some(8);
    d.focus_end_action = Some("overlay".into());
    s.dispatch(Action::CreateTask { draft: d }, now()).unwrap();
    let tid = s.snapshot(now()).unwrap().tasks[0].id.clone();

    // 1. 专注结束 10 秒倒数后自动进入全屏休息遮罩，休息时长应为任务自定义的 8 分钟而非全局 5 分钟。
    s.dispatch(Action::StartFocus { task_id: tid.clone() }, now())
        .unwrap();
    for sec in 1..=70 {
        s.tick(now() + Duration::seconds(sec)).unwrap();
    }
    let overlay_break = s.snapshot(now() + Duration::seconds(70)).unwrap().focus.unwrap();
    assert_eq!(overlay_break.kind, "break");
    assert_eq!(overlay_break.planned_seconds, 8 * 60);

    // 2. 停止休息后重新专注，专注结束跳过遮罩再手动点「休息一下」，同样采用 8 分钟。
    let t1 = now() + Duration::seconds(80);
    s.dispatch(Action::StopFocus, t1).unwrap();
    s.dispatch(Action::StartFocus { task_id: tid.clone() }, t1).unwrap();
    for sec in 1..=60 {
        s.tick(t1 + Duration::seconds(sec)).unwrap();
    }
    s.dispatch(Action::DismissFocusEndPrompt, t1 + Duration::seconds(60))
        .unwrap();
    s.dispatch(Action::StartBreak, t1 + Duration::seconds(60))
        .unwrap();
    let manual_break = s.snapshot(t1 + Duration::seconds(60)).unwrap().focus.unwrap();
    assert_eq!(manual_break.kind, "break");
    assert_eq!(manual_break.planned_seconds, 8 * 60);

    // 3. 备份导入完整保留任务级休息时长。
    let backup = s.export_backup().unwrap();
    let mut restored = Store::memory(now()).unwrap();
    restored.import_backup(&backup, now()).unwrap();
    let task = restored
        .snapshot(now())
        .unwrap()
        .tasks
        .into_iter()
        .find(|t| t.id == tid)
        .unwrap();
    assert_eq!(task.break_minutes, Some(8));
}

// 2026-12-01：阴历生日自动换算每年公历日期、支持前一天 17:00 跨年提醒、勾选顺延下一年与备份恢复。
#[test]
fn lunar_yearly_birthday_resolves_solar_date_reminds_ahead_and_rolls_to_next_year() {
    let mut s = Store::memory(now()).unwrap();
    let mut d = draft("妈妈阴历生日", None, "yearly");
    d.calendar = Some("lunar".into());
    d.lunar_month = Some(12);
    d.lunar_day = Some(23);
    d.remind_days_before = Some(1);
    d.remind_time = Some("17:00".into());
    s.dispatch(Action::CreateTask { draft: d }, now()).unwrap();

    // 2026-11-30 创建农历腊月廿三，下次公历应落到 2027-01-30 且展示在 upcoming。
    let snap = s.snapshot(now()).unwrap();
    let task = &snap.tasks[0];
    let tid = task.id.clone();
    assert_eq!(task.calendar.as_deref(), Some("lunar"));
    assert_eq!(task.lunar_month, Some(12));
    assert_eq!(task.lunar_day, Some(23));
    assert_eq!(task.planned_date.as_deref(), Some("2027-01-30"));
    assert!(snap.views.upcoming.contains(&tid));

    // 前一天 2027-01-29 17:00 触发提前提醒。
    let remind_2027 = Local.with_ymd_and_hms(2027, 1, 29, 17, 0, 0).unwrap();
    let r1 = s.snapshot(remind_2027).unwrap().reminder.unwrap();
    assert_eq!(r1.title, "明天是：妈妈阴历生日（01-30）");
    s.dispatch(Action::DismissReminder { snooze: false }, remind_2027)
        .unwrap();

    // 当天 2027-01-30 勾选完成后，自动顺延到下一年农历腊月廿三（2028-01-19）。
    let on_day = Local.with_ymd_and_hms(2027, 1, 30, 10, 0, 0).unwrap();
    s.dispatch(Action::ToggleTask { id: tid.clone() }, on_day)
        .unwrap();
    let rolled = s.snapshot(on_day).unwrap();
    let rolled_task = rolled.tasks.iter().find(|t| t.id == tid).unwrap();
    assert_eq!(rolled_task.planned_date.as_deref(), Some("2028-01-19"));
    assert!(rolled_task.completed_at.is_none());

    // 次年前一天 2028-01-18 17:00 再次自动提醒。
    let remind_2028 = Local.with_ymd_and_hms(2028, 1, 18, 17, 0, 0).unwrap();
    let r2 = s.snapshot(remind_2028).unwrap().reminder.unwrap();
    assert_eq!(r2.title, "明天是：妈妈阴历生日（01-19）");

    // 备份导入完整保留阴历月日配置。
    let backup = s.export_backup().unwrap();
    let mut restored = Store::memory(now()).unwrap();
    restored.import_backup(&backup, now()).unwrap();
    let restored_task = restored
        .snapshot(now())
        .unwrap()
        .tasks
        .into_iter()
        .find(|t| t.id == tid)
        .unwrap();
    assert_eq!(restored_task.calendar.as_deref(), Some("lunar"));
    assert_eq!(restored_task.lunar_month, Some(12));
    assert_eq!(restored_task.lunar_day, Some(23));
}

// 2026-12-02：专注进行中修改任务的「专注结束动作」和「休息时长」时，应同步到当前活跃专注并正常触发全屏休息遮罩。
#[test]
fn updating_task_during_active_focus_syncs_end_action_and_break_minutes() {
    let mut s = Store::memory(now()).unwrap();
    let mut d = draft("测试专注", Some("2026-11-30"), "none");
    d.focus_minutes = Some(1);
    s.dispatch(Action::CreateTask { draft: d.clone() }, now()).unwrap();
    let tid = s.snapshot(now()).unwrap().tasks[0].id.clone();

    s.dispatch(Action::StartFocus { task_id: tid.clone() }, now()).unwrap();

    // 专注开始后（2 秒内，未触发 5 秒休眠中断阈值）将任务改为 1 分钟休息 + 全屏休息遮罩。
    d.break_minutes = Some(1);
    d.focus_end_action = Some("overlay".into());
    s.dispatch(Action::UpdateTask { id: tid.clone(), draft: d }, now() + Duration::seconds(2))
        .unwrap();

    // 走完剩余 58 秒专注 + 10 秒预告倒数，应触发全屏休息遮罩且休息时长为 1 分钟。
    let mut overlay_opened = false;
    for sec in 3..=70 {
        let ev = s.tick(now() + Duration::seconds(sec)).unwrap();
        if ev.open_break_overlay {
            overlay_opened = true;
        }
    }
    assert!(overlay_opened);
    let brk = s.snapshot(now() + Duration::seconds(70)).unwrap().focus.unwrap();
    assert_eq!(brk.kind, "break");
    assert_eq!(brk.planned_seconds, 60);
}

// 2026-12-02：守卫测试——macOS 全屏遮罩层级提升必须在 run_on_main_thread 中执行，防止后台计时线程调用 AppKit 触发 SIGTRAP 崩溃。
#[test]
fn desktop_elevate_overlay_window_runs_on_main_thread() {
    let src = include_str!("../src/desktop.rs");
    let fn_start = src
        .find("fn elevate_overlay_window")
        .expect("elevate_overlay_window 应存在");
    let fn_body = &src[fn_start..fn_start + 900];
    assert!(
        fn_body.contains("run_on_main_thread"),
        "elevate_overlay_window 必须通过 run_on_main_thread 调用 AppKit NSWindow API"
    );
}

// 2026-12-03：无任务一键快速专注支持自定义时长与续接，且计入今日专注时长。
#[test]
fn quick_focus_starts_records_and_continues_without_task() {
    let mut s = Store::memory(now()).unwrap();
    s.dispatch(
        Action::StartQuickFocus {
            minutes: Some(1),
            title: Some("深度编码".into()),
        },
        now(),
    )
    .unwrap();
    let f = s.snapshot(now()).unwrap().focus.unwrap();
    assert!(f.task_id.is_none());
    assert_eq!(f.title, "深度编码");
    assert_eq!(f.planned_seconds, 60);

    for sec in 1..=60 {
        s.tick(now() + Duration::seconds(sec)).unwrap();
    }
    let after = s.snapshot(now() + Duration::seconds(60)).unwrap();
    assert_eq!(after.focus.as_ref().unwrap().phase, "finished");
    assert_eq!(after.stats.focus_seconds, 60);

    s.dispatch(Action::ContinueFocus, now() + Duration::seconds(61))
        .unwrap();
    let next = s.snapshot(now() + Duration::seconds(61)).unwrap().focus.unwrap();
    assert_eq!(next.title, "深度编码");
    assert_eq!(next.planned_seconds, 60);
    assert_eq!(next.phase, "running");
}

// 2026-12-03：会议免打扰（1 小时 / 持续）统一由后端抑制喝水提醒，并在 1 小时到期后自动复位。
#[test]
fn dnd_suppresses_hydration_and_auto_resets_after_one_hour() {
    let mut s = Store::memory(now()).unwrap();
    s.dispatch(Action::SetDnd { mode: "1h".into() }, now())
        .unwrap();
    let snap = s.snapshot(now()).unwrap();
    assert!(snap.dnd_active);
    assert_eq!(snap.settings.dnd_mode, "1h");

    // 46 分钟后原本应触发 45 分钟喝水提醒，免打扰期内应被完全抑制。
    let ev = s.tick(now() + Duration::minutes(46)).unwrap();
    assert!(!ev.water_due);
    assert!(!s.snapshot(now() + Duration::minutes(46)).unwrap().hydration.pending);

    // 61 分钟后 1 小时免打扰自动到期复位。
    s.tick(now() + Duration::minutes(61)).unwrap();
    let expired = s.snapshot(now() + Duration::minutes(61)).unwrap();
    assert!(!expired.dnd_active);
    assert_eq!(expired.settings.dnd_mode, "off");
    assert!(expired.settings.dnd_until.is_none());
}

// 2026-12-03：界面语言支持 zh/en 校验持久化，且英文模式下快速专注与休息使用英文默认标题。
#[test]
fn language_setting_validates_and_localizes_default_focus_titles() {
    let mut s = Store::memory(now()).unwrap();
    let mut bad = s.settings.clone();
    bad.language = "fr".into();
    assert!(s.dispatch(Action::SaveSettings { settings: bad }, now()).is_err());

    let mut en = s.settings.clone();
    en.language = "en".into();
    s.dispatch(Action::SaveSettings { settings: en }, now()).unwrap();
    s.dispatch(
        Action::StartQuickFocus {
            minutes: Some(1),
            title: None,
        },
        now(),
    )
    .unwrap();
    assert_eq!(s.snapshot(now()).unwrap().focus.unwrap().title, "Quick Focus");
    s.dispatch(Action::StopFocus, now() + Duration::seconds(10))
        .unwrap();
    s.dispatch(Action::StartBreak, now() + Duration::seconds(11))
        .unwrap();
    assert_eq!(
        s.snapshot(now() + Duration::seconds(11))
            .unwrap()
            .focus
            .unwrap()
            .title,
        "Take a quick break"
    );
}
