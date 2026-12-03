// 2026-12-03：固定计划面板接入中英文双语，保留卡片左侧一步打卡圆圈与近两周记录补记。
// 2026-12-01：子页面统一接入 SubpageHeader 返回头与 sp-form 表单规范。
import { useRef, useState } from 'react';
import type { Language, Snapshot, Send, RoutineDraft, RoutinePlan, RoutineDay } from '../lib/types';
import { DatePicker } from './DatePicker';
import { SubpageHeader } from './SubpageHeader';
import { TimePicker } from './TimePicker';
import { dateLabel } from '../lib/format';
import { getWeekdays, tr } from '../lib/i18n';

function statusText(lang: Language, status: RoutineDay['status']): string {
  const map: Record<RoutineDay['status'], [string, string]> = {
    completed: ['已完成', 'Done'],
    skipped: ['已跳过', 'Skipped'],
    pending: ['待完成', 'Pending'],
    unrecorded: ['未记录', 'Missed'],
    scheduled: ['已安排', 'Scheduled'],
  };
  return lang === 'en' ? map[status][1] : map[status][0];
}

export function RoutineDayEditor({ day, lang = 'zh', send, onClose }: { day: RoutineDay; lang?: Language; send: Send; onClose: () => void }) {
  const form = useRef<HTMLFormElement>(null);
  const [time, setTime] = useState(day.time);
  const [saving, setSaving] = useState(false);
  async function save(status: 'pending' | 'skipped' | 'completed') {
    if (saving || !form.current?.reportValidity()) return;
    setSaving(true);
    if (await send({ op: 'routine_day', id: day.ruleId, date: day.date, status, time })) onClose();
    setSaving(false);
  }
  return <form ref={form} className="task-editor" onSubmit={e => { e.preventDefault(); void save('pending'); }}>
    <SubpageHeader title={tr(lang, '这一天的记录', 'Daily Record')} onBack={onClose} />
    <div className="sp-form">
      <h3 className="full-title">{day.title}</h3>
      <p className="helper">{day.date} · {statusText(lang, day.status)}</p>
      <TimePicker label={tr(lang, '当天时间', 'Time')} value={time} onChange={setTime} />
      <div className="sp-actions">
        <button type="button" className="btn-ghost" disabled={saving} onClick={() => void save('skipped')}>{tr(lang, '跳过这天', 'Skip day')}</button>
        <button type="button" className="btn-sage sp-submit-btn" disabled={saving} onClick={() => void save('completed')}>{tr(lang, '记为完成', 'Mark done')}</button>
      </div>
      <button type="submit" className="text-button" disabled={saving}>{tr(lang, '保存时间 · 设为待完成', 'Save time · Mark pending')}</button>
    </div>
  </form>;
}

function RoutineEditor({ plan, today, lang, send, onClose }: { plan?: RoutinePlan; today: string; lang: Language; send: Send; onClose: () => void }) {
  const [draft, setDraft] = useState<RoutineDraft>(plan?.draft ?? { title: '', note: '', startDate: today, time: '20:00', weekdays: [1, 2, 3, 4, 5, 6, 7], focusMinutes: 25, remind: true, active: true });
  const [saving, setSaving] = useState(false);
  const weekdays = getWeekdays(lang);
  function patch(v: Partial<RoutineDraft>) { setDraft(d => ({ ...d, ...v })); }
  return <form className="task-editor" aria-label={tr(lang, '编辑固定计划', 'Edit routine')} onSubmit={async e => { e.preventDefault(); if (saving) return; setSaving(true); if (await send({ op: 'save_routine', id: plan?.id ?? null, draft })) onClose(); setSaving(false); }}>
    <SubpageHeader title={plan ? tr(lang, '调整固定计划', 'Edit Routine') : tr(lang, '坚持一件小事', 'New Routine')} onBack={onClose} />
    <div className="sp-form">
      <input className="sp-input" autoFocus aria-label={tr(lang, '计划名称', 'Routine title')} placeholder={tr(lang, '例如：更新小说', 'e.g. Read 20 pages')} required maxLength={200} value={draft.title} onChange={e => patch({ title: e.target.value })} />
      <DatePicker label={tr(lang, '开始日期', 'Start date')} value={draft.startDate} today={today} clearable={false} onChange={v => patch({ startDate: v ?? today })} />
      <TimePicker label={tr(lang, '计划时间', 'Time')} value={draft.time} onChange={v => patch({ time: v })} />
      <div className="field-caption">{tr(lang, '重复日期', 'Repeat days')}</div>
      <div className="day-presets">
        <button type="button" className="text-button" onClick={() => patch({ weekdays: [1, 2, 3, 4, 5, 6, 7] })}>{tr(lang, '每天', 'Every day')}</button>
        <button type="button" className="text-button" onClick={() => patch({ weekdays: [1, 2, 3, 4, 5] })}>{tr(lang, '工作日', 'Weekdays')}</button>
      </div>
      <div className="weekday-options">
        {weekdays.map((d, i) => (
          <button key={d} type="button" aria-label={lang === 'en' ? d : `星期${d}`} aria-pressed={draft.weekdays.includes(i + 1)} onClick={() => patch({ weekdays: draft.weekdays.includes(i + 1) ? draft.weekdays.filter(v => v !== i + 1) : [...draft.weekdays, i + 1] })}>
            {d}
          </button>
        ))}
      </div>
      <label className="sp-field-row"><span>{tr(lang, '专注分钟', 'Focus min')}</span><input className="sp-input" aria-label={tr(lang, '计划专注分钟', 'Routine focus minutes')} type="number" required min={1} max={240} value={draft.focusMinutes} onChange={e => patch({ focusMinutes: e.target.valueAsNumber })} /></label>
      <label className="sp-check-label"><input type="checkbox" checked={draft.remind} onChange={e => patch({ remind: e.target.checked })} />{tr(lang, '到时间提醒我', 'Remind me on time')}</label>
      <textarea className="sp-textarea" aria-label={tr(lang, '计划说明', 'Routine notes')} placeholder={tr(lang, '要坚持做什么、做到什么程度…', 'Notes or target…')} maxLength={5000} rows={3} value={draft.note} onChange={e => patch({ note: e.target.value })} />
      <div className="sp-actions"><button type="button" className="btn-ghost" onClick={onClose}>{tr(lang, '取消', 'Cancel')}</button><button className="btn-sage sp-submit-btn" type="submit" disabled={saving || !draft.title.trim() || !draft.weekdays.length}>{saving ? tr(lang, '正在保存…', 'Saving…') : tr(lang, '保存计划', 'Save')}</button></div>
    </div>
  </form>;
}

export function RoutinePanel({ snapshot: s, send, busy }: { snapshot: Snapshot; send: Send; busy: boolean }) {
  const [editing, setEditing] = useState<RoutinePlan | 'new' | null>(null);
  const [day, setDay] = useState<RoutineDay | null>(null);
  const [history, setHistory] = useState(false);
  const lang: Language = s.settings.language ?? 'zh';
  const weekdays = getWeekdays(lang);
  if (editing) return <RoutineEditor key={editing === 'new' ? 'new' : editing.id} plan={editing === 'new' ? undefined : editing} today={s.today} lang={lang} send={send} onClose={() => setEditing(null)} />;
  if (day) return <RoutineDayEditor key={`${day.ruleId}:${day.date}`} day={day} lang={lang} send={send} onClose={() => setDay(null)} />;
  if (history) {
    const records = s.routines.days.filter(d => d.date <= s.today);
    return <div className="feature-body">
      <SubpageHeader title={tr(lang, '近两周记录', 'Recent 2 Weeks')} onBack={() => setHistory(false)} />
      {!records.length && <div className="empty-state">{tr(lang, '近两周还没有计划记录', 'No routine records in the past 2 weeks.')}</div>}
      {records.map(d => <button type="button" className="day-record" key={`${d.ruleId}:${d.date}`} onClick={() => setDay(d)}><span><strong>{d.title}</strong><small>{dateLabel(d.date, s.today, lang)} · {d.time}</small></span><span className={`status-badge ${d.status}`}>{statusText(lang, d.status)}</span></button>)}
    </div>;
  }
  const todayMap = new Map(s.routines.days.filter(d => d.date === s.today).map(d => [d.ruleId, d]));
  return <div className="feature-body">
    <div className="section-title">
      <span>{tr(lang, '每天，留一点进展', 'Small daily steps')}</span>
      <span className="routine-header-actions">
        <button type="button" className="text-button" onClick={() => setHistory(true)}>{tr(lang, '查看记录', 'History')}</button>
        <button type="button" className="btn-sage" onClick={() => setEditing('new')}>{tr(lang, '＋ 新计划', '+ New')}</button>
      </span>
    </div>
    {!s.routines.plans.length && <div className="empty-state">{tr(lang, '从一件想坚持的事开始', 'Start with one small habit to keep.')}</div>}
    {s.routines.plans.map(p => {
      const todayDay = todayMap.get(p.id);
      const isDone = todayDay?.status === 'completed';
      return <div className={`routine-card ${p.draft.active ? '' : 'paused'}`} key={p.id}>
        <div className="routine-card-head">
          {todayDay && <button type="button" className={`task-check routine-quick-check ${isDone ? 'done' : ''}`} aria-label={`${isDone ? tr(lang, '撤销今日打卡', 'Undo today') : tr(lang, '今日一键打卡', 'Complete today')}${lang === 'en' ? ': ' : '：'}${p.draft.title}`} title={isDone ? tr(lang, '撤销今日完成', 'Mark pending') : tr(lang, '一键打卡完成', 'Complete today')} disabled={busy} onClick={() => void send({ op: 'routine_day', id: todayDay.ruleId, date: todayDay.date, status: isDone ? 'pending' : 'completed', time: todayDay.time })}>{isDone ? '✓' : ''}</button>}
          <button type="button" className="plain-content" title={p.draft.title} onClick={() => setEditing(p)}>
            <strong>{p.draft.title}</strong>
            <span className="helper">
              {p.draft.time} · {lang === 'en' ? p.draft.weekdays.map(d => weekdays[d - 1]).join(', ') : `每周 ${p.draft.weekdays.map(d => weekdays[d - 1]).join('、')}`} · {p.draft.focusMinutes} {tr(lang, '分钟', 'min')}
            </span>
          </button>
          {todayDay && <button type="button" className={`status-badge status-trigger ${todayDay.status}`} title={tr(lang, '调整今天的记录', 'Adjust today')} onClick={() => setDay(todayDay)}>{tr(lang, `今日${statusText(lang, todayDay.status)}`, statusText(lang, todayDay.status))}</button>}
        </div>
        <div className="routine-progress">
          <span>{lang === 'en' ? `This week ${p.completed}/${p.expected} done · ${p.skipped} skipped` : `本周 ${p.completed}/${p.expected} 完成 · ${p.skipped} 跳过`}</span>
          <button type="button" className="text-button" title={p.draft.active ? tr(lang, '明日起暂停', 'Pause from tomorrow') : tr(lang, '明日起恢复', 'Resume from tomorrow')} disabled={busy} onClick={() => void send({ op: 'save_routine', id: p.id, draft: { ...p.draft, active: !p.draft.active } })}>{p.draft.active ? tr(lang, '暂停', 'Pause') : tr(lang, '恢复', 'Resume')}</button>
        </div>
        <progress max={Math.max(1, p.expected)} value={p.completed} aria-label={`${p.draft.title}${tr(lang, '本周完成进度', ' weekly progress')}`} />
      </div>;
    })}
  </div>;
}
