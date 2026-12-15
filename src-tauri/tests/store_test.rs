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
    let src = include_str!("../src/desktop/window.rs");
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

// 2026-12-07：自动会议/投屏免打扰统一收口到 dnd_active，抑制喝水与专注结束强遮罩，结束自动恢复。
#[test]
fn auto_meeting_dnd_mutes_reminders_and_focus_overlay_until_meeting_ends() {
    use lamby_lib::presence::SystemProbe;

    let mut s = Store::memory(now()).unwrap();
    let mut cfg = s.settings.clone();
    cfg.focus_end_action = "overlay".into();
    s.dispatch(Action::SaveSettings { settings: cfg }, now())
        .unwrap();

    // 检测到麦克风使用（开会中），自动激活免打扰。
    let mic_probe = SystemProbe {
        meeting_reason: Some("mic".into()),
        ..Default::default()
    };
    let ev = s.apply_presence(&mic_probe, now()).unwrap();
    assert!(ev.state_changed);
    let snap = s.snapshot(now()).unwrap();
    assert!(snap.dnd_active);
    assert!(snap.auto_dnd_active);
    assert_eq!(snap.auto_dnd_reason.as_deref(), Some("mic"));

    // 开会期间原本到点的喝水提醒被抑制。
    let tick_ev = s.tick(now() + Duration::minutes(46)).unwrap();
    assert!(!tick_ev.water_due);

    // 开会期间专注自然结束，不弹出全屏休息倒数遮罩避免打断投屏。
    let start = now() + Duration::minutes(47);
    s.dispatch(
        Action::StartQuickFocus {
            minutes: Some(1),
            title: Some("会中记录".into()),
        },
        start,
    )
    .unwrap();
    for sec in 1..=60 {
        s.tick(start + Duration::seconds(sec)).unwrap();
    }
    assert!(s
        .snapshot(start + Duration::seconds(60))
        .unwrap()
        .focus_end_prompt
        .is_none());

    // 会议结束（麦克风释放），自动恢复正常状态。
    let idle_probe = SystemProbe::default();
    let end_time = start + Duration::seconds(65);
    s.apply_presence(&idle_probe, end_time).unwrap();
    let after = s.snapshot(end_time).unwrap();
    assert!(!after.dnd_active);
    assert!(!after.auto_dnd_active);
    assert!(after.auto_dnd_reason.is_none());

    // 关闭自动会议免打扰开关后，麦克风信号不再触发免打扰。
    let mut disabled = s.settings.clone();
    disabled.auto_meeting_dnd = false;
    s.dispatch(Action::SaveSettings { settings: disabled }, end_time)
        .unwrap();
    s.apply_presence(&mic_probe, end_time + Duration::seconds(2))
        .unwrap();
    let muted_off = s.snapshot(end_time + Duration::seconds(2)).unwrap();
    assert!(!muted_off.dnd_active);
    assert!(!muted_off.auto_dnd_active);
}

// 2026-12-07：离开工位无感检测——看视频防息屏不误判、闲置归来顺延喝水、锁屏立即离开并支持可选暂停专注。
#[test]
fn away_detection_avoids_video_false_positive_and_defers_hydration_on_return() {
    use lamby_lib::presence::SystemProbe;

    let mut s = Store::memory(now()).unwrap();
    // 1. 看视频/演示（display_sleep_prevented=true）即便 10 分钟不碰键鼠，既不离开也不打瞌睡。
    let watching_video = SystemProbe {
        idle_seconds: 600,
        display_sleep_prevented: true,
        ..Default::default()
    };
    s.apply_presence(&watching_video, now() + Duration::minutes(10))
        .unwrap();
    let v_snap = s.snapshot(now() + Duration::minutes(10)).unwrap();
    assert!(!v_snap.away_active);
    assert!(!v_snap.system_sleepy);

    // 2. 正常闲置 3 分钟（180s）触发精准系统打瞌睡，但尚未到达 5 分钟离开阈值。
    let sleepy_time = now() + Duration::minutes(13);
    s.apply_presence(
        &SystemProbe {
            idle_seconds: 185,
            ..Default::default()
        },
        sleepy_time,
    )
    .unwrap();
    let sleepy_snap = s.snapshot(sleepy_time).unwrap();
    assert!(sleepy_snap.system_sleepy);
    assert!(!sleepy_snap.away_active);

    // 3. 闲置满 5 分钟（300s）进入离开态；离开 6 分钟后回来动键鼠，自动顺延下一轮喝水提醒（45m）。
    let away_time = now() + Duration::minutes(40);
    s.apply_presence(
        &SystemProbe {
            idle_seconds: 300,
            ..Default::default()
        },
        away_time,
    )
    .unwrap();
    assert!(s.snapshot(away_time).unwrap().away_active);

    let return_time = away_time + Duration::minutes(6);
    let ret_ev = s
        .apply_presence(
            &SystemProbe {
                idle_seconds: 0,
                ..Default::default()
            },
            return_time,
        )
        .unwrap();
    assert!(ret_ev.returned_from_away_secs.is_some_and(|secs| secs >= 300));
    let ret_snap = s.snapshot(return_time).unwrap();
    assert!(!ret_snap.away_active);
    assert!(!ret_snap.hydration.pending);
    assert_eq!(
        ret_snap.hydration.next_at,
        return_time + Duration::minutes(s.settings.hydration_interval_minutes)
    );

    // 4. 开启 pause_focus_on_away 时，锁屏立刻暂停运行中的专注并标记 interrupted。
    let mut cfg = s.settings.clone();
    cfg.pause_focus_on_away = true;
    s.dispatch(Action::SaveSettings { settings: cfg }, return_time)
        .unwrap();
    s.dispatch(
        Action::StartQuickFocus {
            minutes: Some(25),
            title: Some("编码".into()),
        },
        return_time + Duration::seconds(5),
    )
    .unwrap();
    let lock_ev = s
        .apply_presence(
            &SystemProbe {
                screen_locked: true,
                ..Default::default()
            },
            return_time + Duration::seconds(20),
        )
        .unwrap();
    assert!(lock_ev.should_pause_focus);
    let paused = s
        .snapshot(return_time + Duration::seconds(20))
        .unwrap()
        .focus
        .unwrap();
    assert_eq!(paused.phase, "paused");
    assert!(paused.interrupted);
}

// 2026-12-07：校验 v0.4 新增设置项（白噪音类型/音量、离开阈值）并保持合法配置持久化。
#[test]
fn v04_ambient_and_away_settings_validate_and_persist() {
    let mut s = Store::memory(now()).unwrap();

    let mut bad_sound = s.settings.clone();
    bad_sound.ambient_sound = "ocean".into();
    assert!(s
        .dispatch(Action::SaveSettings { settings: bad_sound }, now())
        .is_err());

    let mut bad_vol = s.settings.clone();
    bad_vol.ambient_volume = 120;
    assert!(s
        .dispatch(Action::SaveSettings { settings: bad_vol }, now())
        .is_err());

    let mut bad_idle = s.settings.clone();
    bad_idle.idle_reset_minutes = 0;
    assert!(s
        .dispatch(Action::SaveSettings { settings: bad_idle }, now())
        .is_err());

    let mut good = s.settings.clone();
    good.ambient_sound = "rain".into();
    good.ambient_volume = 45;
    good.ambient_only_during_focus = false;
    good.idle_reset_minutes = 8;
    good.edge_peek = false;
    good.global_shortcuts = false;
    s.dispatch(Action::SaveSettings { settings: good }, now())
        .unwrap();
    let snap = s.snapshot(now()).unwrap();
    assert_eq!(snap.settings.ambient_sound, "rain");
    assert_eq!(snap.settings.ambient_volume, 45);
    assert!(!snap.settings.ambient_only_during_focus);
    assert_eq!(snap.settings.idle_reset_minutes, 8);
    assert!(!snap.settings.edge_peek);
    assert!(!snap.settings.global_shortcuts);
}

// 2026-12-14：验证后台闲置 tick 不产生冗余状态变更、专注与到期才会触发 state_changed，以及 GROUP BY 聚合与 sessions_task_id 索引正确生效。
#[test]
fn idle_tick_skips_state_change_and_tasks_group_by_aggregates_focus_seconds() {
    let mut s = Store::memory(now()).unwrap();
    // 1. 闲置状态下连续 tick 仅推进时间，不应触发 state_changed。
    let idle1 = s.tick(now() + Duration::seconds(1)).unwrap();
    assert!(!idle1.state_changed);
    assert!(!idle1.water_due);
    let idle2 = s.tick(now() + Duration::seconds(2)).unwrap();
    assert!(!idle2.state_changed);

    // 2. 创建两个任务并各跑一段专注，验证 GROUP BY 聚合准确累加各自 focus_seconds。
    s.dispatch(
        Action::CreateTask {
            draft: draft("任务 A", Some("2026-11-30"), "none"),
        },
        now() + Duration::seconds(3),
    )
    .unwrap();
    s.dispatch(
        Action::CreateTask {
            draft: draft("任务 B", Some("2026-11-30"), "none"),
        },
        now() + Duration::seconds(3),
    )
    .unwrap();
    let snap = s.snapshot(now() + Duration::seconds(3)).unwrap();
    let id_a = snap.tasks.iter().find(|t| t.title == "任务 A").unwrap().id.clone();
    let id_b = snap.tasks.iter().find(|t| t.title == "任务 B").unwrap().id.clone();

    // 任务 A 跑两段（10s + 15s = 25s），任务 B 跑 0s。
    let t0 = now() + Duration::seconds(4);
    s.dispatch(Action::StartFocus { task_id: id_a.clone() }, t0).unwrap();
    for i in 1..=10 {
        let ev = s.tick(t0 + Duration::seconds(i)).unwrap();
        assert!(ev.state_changed, "运行中专注每秒推进应标记 state_changed");
    }
    s.dispatch(Action::StopFocus, t0 + Duration::seconds(10)).unwrap();

    let t1 = t0 + Duration::seconds(11);
    s.dispatch(Action::StartFocus { task_id: id_a.clone() }, t1).unwrap();
    for i in 1..=15 {
        s.tick(t1 + Duration::seconds(i)).unwrap();
    }
    // 暂停后 tick 不再产生 state_changed。
    s.dispatch(Action::PauseFocus, t1 + Duration::seconds(15)).unwrap();
    let paused_tick = s.tick(t1 + Duration::seconds(16)).unwrap();
    assert!(!paused_tick.state_changed);

    s.dispatch(Action::StopFocus, t1 + Duration::seconds(17)).unwrap();
    let after = s.snapshot(t1 + Duration::seconds(17)).unwrap();
    let task_a = after.tasks.iter().find(|t| t.id == id_a).unwrap();
    let task_b = after.tasks.iter().find(|t| t.id == id_b).unwrap();
    assert_eq!(task_a.focus_seconds, 25);
    assert_eq!(task_b.focus_seconds, 0);
}

// 2026-12-14：验证状态机准确性——离开满阈值后继续保持 system_sleepy 不突兀醒来、短阈值自适应、回归后空闲 10s 不卡死 away_active、防息屏唤醒不误判回归。
#[test]
fn presence_state_machine_keeps_sleepy_while_away_and_recovers_cleanly() {
    use lamby_lib::presence::SystemProbe;

    let mut s = Store::memory(now()).unwrap();
    // 1. 闲置 5 分钟进入离开态时，system_sleepy 必须保持 true（避免小羊 3 分钟睡着、5 分钟突然睁眼醒来）。
    let t_away = now() + Duration::minutes(5);
    s.apply_presence(
        &SystemProbe {
            idle_seconds: 300,
            ..Default::default()
        },
        t_away,
    )
    .unwrap();
    let away_snap = s.snapshot(t_away).unwrap();
    assert!(away_snap.away_active);
    assert!(away_snap.system_sleepy);

    // 2. 离开期间若后台程序短暂触发 display_sleep_prevented，但 idle_seconds 仍 >= 阈值，不应误判为已回到工位。
    let t_bg = t_away + Duration::minutes(1);
    s.apply_presence(
        &SystemProbe {
            idle_seconds: 360,
            display_sleep_prevented: true,
            ..Default::default()
        },
        t_bg,
    )
    .unwrap();
    assert!(s.snapshot(t_bg).unwrap().away_active);

    // 3. 真正回到工位后动了一下鼠标并静看屏幕 10 秒（idle_seconds=10 < 300），必须正常解除 away_active 而不卡死。
    let t_return = t_away + Duration::minutes(6);
    let ret_ev = s
        .apply_presence(
            &SystemProbe {
                idle_seconds: 10,
                ..Default::default()
            },
            t_return,
        )
        .unwrap();
    assert!(ret_ev.returned_from_away_secs.is_some());
    let ret_snap = s.snapshot(t_return).unwrap();
    assert!(!ret_snap.away_active);
    assert!(!ret_snap.system_sleepy);

    // 4. 当用户将离开阈值调低至 2 分钟（< 180s）时，达到 2 分钟同样同时进入 away_active 与 system_sleepy。
    let mut cfg = s.settings.clone();
    cfg.idle_reset_minutes = 2;
    s.dispatch(Action::SaveSettings { settings: cfg }, t_return + Duration::seconds(1))
        .unwrap();
    let t_short = t_return + Duration::minutes(3);
    s.apply_presence(
        &SystemProbe {
            idle_seconds: 120,
            ..Default::default()
        },
        t_short,
    )
    .unwrap();
    let short_snap = s.snapshot(t_short).unwrap();
    assert!(short_snap.away_active);
    assert!(short_snap.system_sleepy);
}

// 2026-12-14：验证 20-20-20 护眼微提醒、与喝水互斥防堆叠、离开归来顺延、自定义皮肤校验、近 7 天周统计与轻量 tick_state。
#[test]
fn eye_care_weekly_stats_custom_skin_and_tick_state_work_end_to_end() {
    use lamby_lib::presence::SystemProbe;

    let mut s = Store::memory(now()).unwrap();

    // 1. 合法自定义皮肤标识通过，非法路径穿越被拒绝。
    let mut custom_ok = s.settings.clone();
    custom_ok.skin = "custom:my-cat_01".into();
    custom_ok.eye_care_enabled = true;
    custom_ok.eye_care_interval_minutes = 20;
    s.dispatch(Action::SaveSettings { settings: custom_ok }, now())
        .unwrap();

    let mut custom_bad = s.settings.clone();
    custom_bad.skin = "custom:../evil".into();
    assert!(s
        .dispatch(Action::SaveSettings { settings: custom_bad }, now())
        .is_err());

    // 2. 20 分钟后触发护眼提醒（此时尚未到 45 分钟喝水）。
    for m in 1..=20 {
        s.tick(now() + Duration::minutes(m)).unwrap();
    }
    let at20 = now() + Duration::minutes(20);
    let ts = s.tick_state(at20, None).unwrap();
    assert!(ts.eye_care.pending);
    assert!(!ts.hydration.pending);

    // 确认远眺后推迟至下一个 20 分钟；稍后则推迟 5 分钟。
    s.dispatch(Action::SnoozeEyeCare, at20).unwrap();
    assert!(!s.snapshot(at20).unwrap().eye_care.pending);
    for m in 1..=5 {
        s.tick(at20 + Duration::minutes(m)).unwrap();
    }
    assert!(s.snapshot(at20 + Duration::minutes(5)).unwrap().eye_care.pending);
    s.dispatch(Action::ConfirmEyeCare, at20 + Duration::minutes(5))
        .unwrap();
    assert!(!s.snapshot(at20 + Duration::minutes(5)).unwrap().eye_care.pending);

    // 3. 当喝水与护眼同时到期时，喝水优先且互斥不堆叠。
    for m in 6..=25 {
        s.tick(at20 + Duration::minutes(m)).unwrap();
    }
    let at45 = now() + Duration::minutes(45);
    let snap45 = s.snapshot(at45).unwrap();
    assert!(snap45.hydration.pending);
    assert!(!snap45.eye_care.pending);

    // 4. 离开工位达到阈值归来后，护眼与喝水一并温柔顺延。
    s.apply_presence(
        &SystemProbe {
            idle_seconds: 300,
            ..Default::default()
        },
        at45 + Duration::minutes(1),
    )
    .unwrap();
    let returned_at = at45 + Duration::minutes(7);
    s.apply_presence(
        &SystemProbe {
            idle_seconds: 0,
            ..Default::default()
        },
        returned_at,
    )
    .unwrap();
    let after_ret = s.snapshot(returned_at).unwrap();
    assert!(!after_ret.eye_care.pending);
    assert_eq!(after_ret.eye_care.next_at, returned_at + Duration::minutes(20));

    // 5. 近 7 天节律统计返回连续 7 日，并在今天记录一次专注与喝水后准确反映。
    s.dispatch(
        Action::StartQuickFocus {
            minutes: Some(1),
            title: Some("周统计验证".into()),
        },
        returned_at + Duration::seconds(1),
    )
    .unwrap();
    for sec in 2..=31 {
        s.tick(returned_at + Duration::seconds(sec)).unwrap();
    }
    let live_ts = s.tick_state(returned_at + Duration::seconds(31), None).unwrap();
    assert_eq!(live_ts.today_focus_seconds, 30);
    let week_snap = s.snapshot(returned_at + Duration::seconds(31)).unwrap();
    assert_eq!(week_snap.weekly_stats.len(), 7);
    assert_eq!(week_snap.weekly_stats.last().unwrap().date, week_snap.today);
    assert_eq!(week_snap.weekly_stats.last().unwrap().focus_seconds, 30);
}

// 2026-12-15：验证 v0.6 前台应用自动静默名单、菜单栏开关持久化与全屏休息遮罩一键延后 5 分钟。
#[test]
fn v06_quiet_apps_auto_dnd_and_break_postpone_work_end_to_end() {
    use lamby_lib::presence::SystemProbe;

    let mut s = Store::memory(now()).unwrap();
    let mut cfg = s.settings.clone();
    cfg.auto_meeting_dnd = false;
    cfg.tray_status_enabled = false;
    cfg.quiet_apps = vec!["  OBS ".into(), "obs".into(), "Keynote".into()];
    s.dispatch(Action::SaveSettings { settings: cfg }, now())
        .unwrap();
    assert_eq!(s.settings.quiet_apps, vec!["OBS", "Keynote"]);
    assert!(!s.settings.tray_status_enabled);

    // 命中静默应用时自动静音，切走后自动恢复。
    s.apply_presence(
        &SystemProbe {
            frontmost_app: Some("OBS Studio".into()),
            ..Default::default()
        },
        now() + Duration::seconds(2),
    )
    .unwrap();
    let muted = s.snapshot(now() + Duration::seconds(2)).unwrap();
    assert!(muted.dnd_active);
    assert!(muted.auto_dnd_active);
    assert_eq!(muted.auto_dnd_reason.as_deref(), Some("app:OBS Studio"));

    s.apply_presence(
        &SystemProbe {
            frontmost_app: Some("Cursor".into()),
            ..Default::default()
        },
        now() + Duration::seconds(4),
    )
    .unwrap();
    let normal = s.snapshot(now() + Duration::seconds(4)).unwrap();
    assert!(!normal.dnd_active);
    assert!(normal.auto_dnd_reason.is_none());

    // 休息阶段支持顺手延后 5 分钟继续专注，并保留 overlay 结束动作。
    let t_break = now() + Duration::seconds(5);
    s.dispatch(Action::StartBreak, t_break).unwrap();
    assert_eq!(s.snapshot(t_break).unwrap().focus.unwrap().kind, "break");
    let t_ext = now() + Duration::seconds(10);
    s.dispatch(Action::ExtendFocus { minutes: 5 }, t_ext)
        .unwrap();
    let extended = s.snapshot(t_ext).unwrap().focus.unwrap();
    assert_eq!(extended.kind, "focus");
    assert_eq!(extended.phase, "running");
    assert_eq!(extended.planned_seconds, 300);
    assert_eq!(extended.end_action.as_deref(), Some("overlay"));
}
