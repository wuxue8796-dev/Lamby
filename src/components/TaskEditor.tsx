// 2026-12-01：支持阴历/阳历纪念日切换、任务级专注/休息时长与结束动作，保存纪念日后自动跳转「日程与纪念」。
// 2026-12-01：接入全局子页面统一返回头与紧凑表单规范，完整保留标记重要、待安排、重复与归档。
// 2026-11-30：按用户要求精简常驻说明小字，保留业务内容与操作反馈。
// 2026-11-30：新增与编辑复用同一份字段，业务验证交由后端。
import { DatePicker } from './DatePicker';
import { SubpageHeader } from './SubpageHeader';
import { TimePicker } from './TimePicker';
import { useState } from 'react';
import { LUNAR_DAYS, LUNAR_MONTHS } from '../lib/format';
import type { FocusEndAction, Send, TaskDraft, Task } from '../lib/types';

const focusEndLabels: Record<FocusEndAction, string> = {
  none: '仅提醒',
  overlay: '全屏休息遮罩',
  lock_screen: '强制系统锁屏',
};

export function TaskEditor({ task, today, inbox, preset = 'task', defaultFocusMinutes = 25, defaultBreakMinutes = 5, defaultFocusEndAction = 'none', send, onClose }: { task?: Task; today: string; inbox?: boolean; preset?: 'task' | 'anniversary'; defaultFocusMinutes?: number; defaultBreakMinutes?: number; defaultFocusEndAction?: FocusEndAction; send: Send; onClose: (savedAnniversary?: boolean) => void }) {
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
  return <form className="task-editor" aria-label={task ? '编辑任务' : '新增任务'} onSubmit={async e => {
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
      title={task ? '编辑这件事' : isAnniversary ? '记下节日 / 纪念日' : '记下一件事'}
      onBack={() => onClose()}
      action={task ? <button type="button" className="sp-sec-action" disabled={saving} onClick={async () => { setSaving(true); const ok = await send({ op: 'archive_task', id: task.id }); setSaving(false); if (ok) onClose(); }}>归档{task.ruleId || task.repeatRule === 'yearly' ? '并停止重复' : ''}</button> : undefined}
    />
    <div className="sp-form">
      <div className="sp-mode-switch" role="group" aria-label="记录类型">
        <button type="button" className={!isAnniversary ? 'active' : ''} aria-pressed={!isAnniversary} onClick={() => switchMode(false)}>普通待办</button>
        <button type="button" className={isAnniversary ? 'active' : ''} aria-pressed={isAnniversary} onClick={() => switchMode(true)}>节日 / 纪念日</button>
      </div>
      <input className="sp-input" autoFocus required maxLength={200} aria-label="任务标题" placeholder={isAnniversary ? '例如：妈妈阴历生日、结婚纪念日、中秋节' : '要做些什么？'} value={draft.title} onChange={e => patch({ title: e.target.value })} />
      {isAnniversary && <div className="sp-field-row">
        <span>历法</span>
        <div className="sp-calendar-switch" role="group" aria-label="历法选择">
          <button type="button" className={!isLunar ? 'active' : ''} aria-pressed={!isLunar} onClick={() => switchCalendar(false)}>阳历</button>
          <button type="button" className={isLunar ? 'active' : ''} aria-pressed={isLunar} onClick={() => switchCalendar(true)}>阴历（农历）</button>
        </div>
      </div>}
      {isLunar ? <div className="sp-field-row">
        <span>阴历日期</span>
        <div className="sp-lunar-pickers">
          <select className="sp-select" aria-label="阴历月份" value={draft.lunarMonth ?? 1} onChange={e => patch({ lunarMonth: Number(e.target.value) })}>
            {LUNAR_MONTHS.map((label, idx) => <option key={label} value={idx + 1}>{label}</option>)}
          </select>
          <select className="sp-select" aria-label="阴历日期" value={draft.lunarDay ?? 1} onChange={e => patch({ lunarDay: Number(e.target.value) })}>
            {LUNAR_DAYS.map((label, idx) => <option key={label} value={idx + 1}>{label}</option>)}
          </select>
        </div>
      </div> : <DatePicker label={isAnniversary ? '阳历日期' : '计划日期'} value={draft.plannedDate} today={today} onChange={plannedDate => patch({ plannedDate, repeatRule: plannedDate ? draft.repeatRule : 'none', remindDaysBefore: plannedDate ? draft.remindDaysBefore : null, remindTime: plannedDate ? draft.remindTime : null })} />}
      <div className="sp-check-row">
        <label className="sp-check-label"><input type="checkbox" checked={draft.important} onChange={e => patch({ important: e.target.checked })} /><span><strong className="star-dot">★</strong> 标记为重要</span></label>
        {!isAnniversary && <button type="button" className="sp-inline-link" onClick={() => patch({ plannedDate: null, repeatRule: 'none', remindDaysBefore: null, remindTime: null })}>先放进待安排</button>}
      </div>
      {!isAnniversary && <>
        <label className="sp-field-row">
          <span>专注分钟</span>
          <input
            className="sp-input"
            type="number"
            min={1}
            max={240}
            aria-label="任务专注分钟"
            placeholder={`默认 ${defaultFocusMinutes} 分钟`}
            value={draft.focusMinutes ?? ''}
            onChange={e => patch({ focusMinutes: e.target.value === '' ? null : e.target.valueAsNumber })}
          />
        </label>
        <label className="sp-field-row">
          <span>休息分钟</span>
          <input
            className="sp-input"
            type="number"
            min={1}
            max={120}
            aria-label="任务休息分钟"
            placeholder={`默认 ${defaultBreakMinutes} 分钟`}
            value={draft.breakMinutes ?? ''}
            onChange={e => patch({ breakMinutes: e.target.value === '' ? null : e.target.valueAsNumber })}
          />
        </label>
        <label className="sp-field-row">
          <span>专注结束</span>
          <select
            className="sp-select"
            aria-label="任务专注结束方式"
            value={draft.focusEndAction ?? ''}
            onChange={e => patch({ focusEndAction: (e.target.value || null) as FocusEndAction | null })}
          >
            <option value="">跟随默认（{focusEndLabels[defaultFocusEndAction]}）</option>
            <option value="none">仅提醒</option>
            <option value="overlay">全屏休息遮罩</option>
            <option value="lock_screen">强制系统锁屏</option>
          </select>
        </label>
      </>}
      <label className="sp-field-row">
        <span>重复</span>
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
          <option value="none">不重复</option>
          <option value="daily">每天</option>
          <option value="weekdays">每个工作日</option>
          <option value="weekly">每周</option>
          <option value="yearly">每年（纪念日 / 节日）</option>
        </select>
      </label>
      {hasScheduleDate && <label className="sp-field-row">
        <span>提醒</span>
        <select
          className="sp-select"
          aria-label="提前提醒"
          value={remindEnabled ? String(draft.remindDaysBefore) : ''}
          onChange={e => {
            if (e.target.value === '') {
              patch({ remindDaysBefore: null, remindTime: null });
            } else {
              patch({ remindDaysBefore: Number(e.target.value), remindTime: draft.remindTime || '17:00' });
            }
          }}
        >
          <option value="">不提醒</option>
          <option value="0">当天提醒</option>
          <option value="1">提前 1 天</option>
          <option value="3">提前 3 天</option>
          <option value="7">提前 7 天</option>
        </select>
      </label>}
      {hasScheduleDate && remindEnabled && <TimePicker label="提醒时间" value={draft.remindTime || '17:00'} onChange={remindTime => patch({ remindTime })} />}
      <textarea className="sp-textarea" aria-label="任务备注" maxLength={5000} placeholder="备注或链接（可选）" rows={2} value={draft.note} onChange={e => patch({ note: e.target.value })} />
      <div className="sp-actions"><button type="submit" className="btn-sage sp-submit-btn" disabled={saving || !draft.title.trim()}>{saving ? '正在保存…' : '保存'}</button></div>
    </div>
  </form>;
}
