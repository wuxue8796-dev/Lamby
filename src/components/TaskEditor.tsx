// 2026-12-03：任务编辑页接入中英文双语，完整保留阳历/阴历纪念日、任务级专注配置与归档能力。
// 2026-12-01：支持阴历/阳历纪念日切换、任务级专注/休息时长与结束动作，保存纪念日后自动跳转「日程与纪念」。
import { DatePicker } from './DatePicker';
import { SubpageHeader } from './SubpageHeader';
import { TimePicker } from './TimePicker';
import { useState } from 'react';
import { LUNAR_DAYS, LUNAR_MONTHS } from '../lib/format';
import { tr } from '../lib/i18n';
import type { FocusEndAction, Language, Send, TaskDraft, Task } from '../lib/types';

export function TaskEditor({ task, today, inbox, preset = 'task', lang = 'zh', defaultFocusMinutes = 25, defaultBreakMinutes = 5, defaultFocusEndAction = 'none', send, onClose }: { task?: Task; today: string; inbox?: boolean; preset?: 'task' | 'anniversary'; lang?: Language; defaultFocusMinutes?: number; defaultBreakMinutes?: number; defaultFocusEndAction?: FocusEndAction; send: Send; onClose: (savedAnniversary?: boolean) => void }) {
  const focusEndLabels: Record<FocusEndAction, string> = {
    none: tr(lang, '仅提醒', 'Reminder only'),
    overlay: tr(lang, '全屏休息遮罩', 'Break overlay'),
    lock_screen: tr(lang, '强制系统锁屏', 'Lock screen'),
  };
  const [draft, setDraft] = useState<TaskDraft>(() => task
    ? {
        title: task.title,
        plannedDate: task.plannedDate,
        important: task.important,
        note: task.note,
        repeatRule: task.repeatRule,
        focusMinutes: task.focusMinutes ?? null,
        breakMinutes: task.breakMinutes ?? null,
        focusEndAction: task.focusEndAction ?? null,
        calendar: task.calendar ?? null,
        lunarMonth: task.lunarMonth ?? null,
        lunarDay: task.lunarDay ?? null,
        remindDaysBefore: task.remindDaysBefore ?? null,
        remindTime: task.remindTime ?? null,
      }
    : preset === 'anniversary'
      ? {
          title: '',
          plannedDate: today,
          important: true,
          note: '',
          repeatRule: 'yearly',
          focusMinutes: null,
          breakMinutes: null,
          focusEndAction: null,
          calendar: null,
          lunarMonth: null,
          lunarDay: null,
          remindDaysBefore: 1,
          remindTime: '17:00',
        }
      : {
          title: '',
          plannedDate: inbox ? null : today,
          important: false,
          note: '',
          repeatRule: 'none',
          focusMinutes: null,
          breakMinutes: null,
          focusEndAction: null,
          calendar: null,
          lunarMonth: null,
          lunarDay: null,
          remindDaysBefore: null,
          remindTime: null,
        });
  const [saving, setSaving] = useState(false);
  function patch(value: Partial<TaskDraft>) { setDraft(d => ({ ...d, ...value })); }
  const remindEnabled = draft.remindDaysBefore !== null && draft.remindDaysBefore !== undefined;
  const isAnniversary = draft.repeatRule === 'yearly';
  const isLunar = isAnniversary && draft.calendar === 'lunar';
  const hasScheduleDate = Boolean(draft.plannedDate) || isLunar;
  function switchMode(anniversary: boolean) {
    if (anniversary) {
      patch({
        repeatRule: 'yearly',
        plannedDate: draft.plannedDate ?? today,
        remindDaysBefore: remindEnabled ? draft.remindDaysBefore : 1,
        remindTime: remindEnabled ? (draft.remindTime || '17:00') : '17:00',
      });
    } else if (draft.repeatRule === 'yearly') {
      patch({ repeatRule: 'none', calendar: null, lunarMonth: null, lunarDay: null });
    }
  }
  function switchCalendar(lunar: boolean) {
    if (lunar) {
      patch({
        repeatRule: 'yearly',
        calendar: 'lunar',
        lunarMonth: draft.lunarMonth ?? 1,
        lunarDay: draft.lunarDay ?? 1,
      });
    } else {
      patch({
        calendar: null,
        lunarMonth: null,
        lunarDay: null,
        plannedDate: draft.plannedDate ?? today,
      });
    }
  }
  return <form className="task-editor" aria-label={task ? tr(lang, '编辑任务', 'Edit task') : tr(lang, '新增任务', 'New task')} onSubmit={async e => {
    e.preventDefault(); if (saving || !draft.title.trim()) return; setSaving(true);
    const payload: TaskDraft = {
      ...draft,
      focusMinutes: draft.focusMinutes && !Number.isNaN(draft.focusMinutes) ? draft.focusMinutes : null,
      breakMinutes: draft.breakMinutes && !Number.isNaN(draft.breakMinutes) ? draft.breakMinutes : null,
      focusEndAction: draft.focusEndAction ?? null,
      calendar: isLunar ? 'lunar' : null,
      lunarMonth: isLunar ? (draft.lunarMonth ?? 1) : null,
      lunarDay: isLunar ? (draft.lunarDay ?? 1) : null,
      remindDaysBefore: hasScheduleDate ? (draft.remindDaysBefore ?? null) : null,
      remindTime: hasScheduleDate && remindEnabled ? (draft.remindTime || '17:00') : null,
    };
    const ok = await send(task ? { op: 'update_task', id: task.id, draft: payload } : { op: 'create_task', draft: payload });
    setSaving(false); if (ok) onClose(payload.repeatRule === 'yearly');
  }}>
    <SubpageHeader
      title={task ? tr(lang, '编辑这件事', 'Edit Task') : isAnniversary ? tr(lang, '记下节日 / 纪念日', 'Add Celebration') : tr(lang, '记下一件事', 'New Task')}
      onBack={() => onClose()}
      action={task ? <button type="button" className="sp-sec-action" disabled={saving} onClick={async () => { setSaving(true); const ok = await send({ op: 'archive_task', id: task.id }); setSaving(false); if (ok) onClose(); }}>{tr(lang, '归档', 'Archive')}{task.ruleId || task.repeatRule === 'yearly' ? tr(lang, '并停止重复', ' & stop repeat') : ''}</button> : undefined}
    />
    <div className="sp-form">
      <div className="sp-mode-switch" role="group" aria-label={tr(lang, '记录类型', 'Entry type')}>
        <button type="button" className={!isAnniversary ? 'active' : ''} aria-pressed={!isAnniversary} onClick={() => switchMode(false)}>{tr(lang, '普通待办', 'Task')}</button>
        <button type="button" className={isAnniversary ? 'active' : ''} aria-pressed={isAnniversary} onClick={() => switchMode(true)}>{tr(lang, '节日 / 纪念日', 'Celebration')}</button>
      </div>
      <input className="sp-input" autoFocus required maxLength={200} aria-label={tr(lang, '任务标题', 'Task title')} placeholder={isAnniversary ? tr(lang, '例如：妈妈阴历生日、结婚纪念日、中秋节', 'e.g. Mom’s birthday, Anniversary') : tr(lang, '要做些什么？', 'What needs to be done?')} value={draft.title} onChange={e => patch({ title: e.target.value })} />
      {isAnniversary && <div className="sp-field-row">
        <span>{tr(lang, '历法', 'Calendar')}</span>
        <div className="sp-calendar-switch" role="group" aria-label={tr(lang, '历法选择', 'Calendar system')}>
          <button type="button" className={!isLunar ? 'active' : ''} aria-pressed={!isLunar} onClick={() => switchCalendar(false)}>{tr(lang, '阳历', 'Solar')}</button>
          <button type="button" className={isLunar ? 'active' : ''} aria-pressed={isLunar} onClick={() => switchCalendar(true)}>{tr(lang, '阴历（农历）', 'Lunar')}</button>
        </div>
      </div>}
      {isLunar ? <div className="sp-field-row">
        <span>{tr(lang, '阴历日期', 'Lunar date')}</span>
        <div className="sp-lunar-pickers">
          <select className="sp-select" aria-label={tr(lang, '阴历月份', 'Lunar month')} value={draft.lunarMonth ?? 1} onChange={e => patch({ lunarMonth: Number(e.target.value) })}>
            {LUNAR_MONTHS.map((label, idx) => <option key={label} value={idx + 1}>{lang === 'en' ? `Month ${idx + 1}` : label}</option>)}
          </select>
          <select className="sp-select" aria-label={tr(lang, '阴历日期', 'Lunar day')} value={draft.lunarDay ?? 1} onChange={e => patch({ lunarDay: Number(e.target.value) })}>
            {LUNAR_DAYS.map((label, idx) => <option key={label} value={idx + 1}>{lang === 'en' ? `Day ${idx + 1}` : label}</option>)}
          </select>
        </div>
      </div> : <DatePicker label={isAnniversary ? tr(lang, '阳历日期', 'Solar date') : tr(lang, '计划日期', 'Planned date')} value={draft.plannedDate} today={today} onChange={plannedDate => patch({ plannedDate, repeatRule: plannedDate ? draft.repeatRule : 'none', remindDaysBefore: plannedDate ? draft.remindDaysBefore : null, remindTime: plannedDate ? draft.remindTime : null })} />}
      <div className="sp-check-row">
        <label className="sp-check-label"><input type="checkbox" checked={draft.important} onChange={e => patch({ important: e.target.checked })} /><span><strong className="star-dot">★</strong> {tr(lang, '标记为重要', 'Mark important')}</span></label>
        {!isAnniversary && <button type="button" className="sp-inline-link" onClick={() => patch({ plannedDate: null, repeatRule: 'none', remindDaysBefore: null, remindTime: null })}>{tr(lang, '先放进待安排', 'Move to Inbox')}</button>}
      </div>
      {!isAnniversary && <>
        <label className="sp-field-row">
          <span>{tr(lang, '专注分钟', 'Focus min')}</span>
          <input
            className="sp-input"
            type="number"
            min={1}
            max={240}
            aria-label={tr(lang, '任务专注分钟', 'Task focus minutes')}
            placeholder={tr(lang, `默认 ${defaultFocusMinutes} 分钟`, `Default ${defaultFocusMinutes}m`)}
            value={draft.focusMinutes ?? ''}
            onChange={e => patch({ focusMinutes: e.target.value === '' ? null : e.target.valueAsNumber })}
          />
        </label>
        <label className="sp-field-row">
          <span>{tr(lang, '休息分钟', 'Break min')}</span>
          <input
            className="sp-input"
            type="number"
            min={1}
            max={120}
            aria-label={tr(lang, '任务休息分钟', 'Task break minutes')}
            placeholder={tr(lang, `默认 ${defaultBreakMinutes} 分钟`, `Default ${defaultBreakMinutes}m`)}
            value={draft.breakMinutes ?? ''}
            onChange={e => patch({ breakMinutes: e.target.value === '' ? null : e.target.valueAsNumber })}
          />
        </label>
        <label className="sp-field-row">
          <span>{tr(lang, '专注结束', 'On finish')}</span>
          <select
            className="sp-select"
            aria-label={tr(lang, '任务专注结束方式', 'Task focus end action')}
            value={draft.focusEndAction ?? ''}
            onChange={e => patch({ focusEndAction: (e.target.value || null) as FocusEndAction | null })}
          >
            <option value="">{tr(lang, `跟随默认（${focusEndLabels[defaultFocusEndAction]}）`, `Default (${focusEndLabels[defaultFocusEndAction]})`)}</option>
            <option value="none">{tr(lang, '仅提醒', 'Reminder only')}</option>
            <option value="overlay">{tr(lang, '全屏休息遮罩', 'Break overlay')}</option>
            <option value="lock_screen">{tr(lang, '强制系统锁屏', 'Lock screen')}</option>
          </select>
        </label>
      </>}
      <label className="sp-field-row">
        <span>{tr(lang, '重复', 'Repeat')}</span>
        <select
          className="sp-select"
          value={draft.repeatRule}
          onChange={e => {
            const nextRule = e.target.value as TaskDraft['repeatRule'];
            if (nextRule === 'yearly' && !remindEnabled) {
              patch({ repeatRule: nextRule, plannedDate: draft.plannedDate ?? today, remindDaysBefore: 1, remindTime: '17:00' });
            } else if (nextRule !== 'yearly') {
              patch({ repeatRule: nextRule, calendar: null, lunarMonth: null, lunarDay: null });
            } else {
              patch({ repeatRule: nextRule });
            }
          }}
        >
          <option value="none">{tr(lang, '不重复', 'Never')}</option>
          <option value="daily">{tr(lang, '每天', 'Daily')}</option>
          <option value="weekdays">{tr(lang, '每个工作日', 'Weekdays')}</option>
          <option value="weekly">{tr(lang, '每周', 'Weekly')}</option>
          <option value="yearly">{tr(lang, '每年（纪念日 / 节日）', 'Yearly (Anniversary)')}</option>
        </select>
      </label>
      {hasScheduleDate && <label className="sp-field-row">
        <span>{tr(lang, '提醒', 'Remind')}</span>
        <select
          className="sp-select"
          aria-label={tr(lang, '提前提醒', 'Advance reminder')}
          value={remindEnabled ? String(draft.remindDaysBefore) : ''}
          onChange={e => {
            if (e.target.value === '') {
              patch({ remindDaysBefore: null, remindTime: null });
            } else {
              patch({ remindDaysBefore: Number(e.target.value), remindTime: draft.remindTime || '17:00' });
            }
          }}
        >
          <option value="">{tr(lang, '不提醒', 'Off')}</option>
          <option value="0">{tr(lang, '当天提醒', 'On the day')}</option>
          <option value="1">{tr(lang, '提前 1 天', '1 day before')}</option>
          <option value="3">{tr(lang, '提前 3 天', '3 days before')}</option>
          <option value="7">{tr(lang, '提前 7 天', '7 days before')}</option>
        </select>
      </label>}
      {hasScheduleDate && remindEnabled && <TimePicker label={tr(lang, '提醒时间', 'Reminder time')} value={draft.remindTime || '17:00'} onChange={remindTime => patch({ remindTime })} />}
      <textarea className="sp-textarea" aria-label={tr(lang, '任务备注', 'Task notes')} maxLength={5000} placeholder={tr(lang, '备注或链接（可选）', 'Notes or links (optional)')} rows={2} value={draft.note} onChange={e => patch({ note: e.target.value })} />
      <div className="sp-actions"><button type="submit" className="btn-sage sp-submit-btn" disabled={saving || !draft.title.trim()}>{saving ? tr(lang, '正在保存…', 'Saving…') : tr(lang, '保存', 'Save')}</button></div>
    </div>
  </form>;
}
