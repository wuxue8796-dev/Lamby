// 2026-12-03：新增极简细线图标快速专注入口、今日回顾复制小结与完整中英文双语支持。
// 2026-12-01：今日视图常驻「节日与纪念」直达入口，支持阴历/阳历纪念日清晰展示与保存后自动定位。
// 2026-11-30：按后端返回的视图列表展示任务，避免前端重复实现日期口径。
import { useState } from 'react';
import type { Language, Snapshot, Send, Task, View } from '../lib/types';
import { dateLabel, daysUntilLabel, duration, lunarLabel } from '../lib/format';
import { tr } from '../lib/i18n';
import { RoutineDayEditor } from './RoutinePanel';
import { TaskEditor } from './TaskEditor';

export function TaskPanel({ snapshot: s, todayAiDoneCount = 0, send, busy, onFocus, view, onViewChange: setView }: { snapshot: Snapshot; todayAiDoneCount?: number; send: Send; busy: boolean; onFocus: () => void; view: View; onViewChange: (view: View) => void }) {
  const [text, setText] = useState('');
  const [editing, setEditing] = useState<Task | 'new' | 'anniversary' | null>(null);
  const [copied, setCopied] = useState<'daily' | 'weekly' | null>(null);
  const lang: Language = s.settings.language ?? 'zh';
  const taskMap = new Map(s.tasks.map(t => [t.id, t]));
  const tasks = s.views[view].map(id => taskMap.get(id)).filter((t): t is Task => !!t);
  const overdue = view === 'today' ? tasks.filter(t => t.plannedDate && t.plannedDate < s.today) : [];
  const upcomingCount = s.views.upcoming.length;
  const nearestUpcoming = upcomingCount > 0 ? taskMap.get(s.views.upcoming[0]) ?? null : null;
  const focusRunning = Boolean(s.focus && s.focus.phase !== 'finished');

  if (editing && editing !== 'new' && editing !== 'anniversary' && editing.ruleId) {
    const day = s.routines.days.find(d => d.taskId === editing.id);
    if (day) return <RoutineDayEditor key={editing.id} day={day} lang={lang} send={send} onClose={() => setEditing(null)} />;
  }
  if (editing) {
    return (
      <TaskEditor
        key={typeof editing === 'string' ? editing : editing.id}
        task={typeof editing === 'string' ? undefined : editing}
        preset={editing === 'anniversary' ? 'anniversary' : 'task'}
        inbox={view === 'inbox'}
        today={s.today}
        lang={lang}
        defaultFocusMinutes={s.settings.focusMinutes}
        defaultBreakMinutes={s.settings.breakMinutes}
        defaultFocusEndAction={s.settings.focusEndAction}
        send={send}
        onClose={savedAnniversary => { setEditing(null); if (savedAnniversary) setView('upcoming'); }}
      />
    );
  }

  async function copyDailySummary() {
    const lines = lang === 'en'
      ? [
          `Lamby · ${s.today} Summary`,
          `· Completed: ${s.stats.completedTasks}`,
          `· Focused: ${duration(s.stats.focusSeconds)}`,
          `· Water: ${s.stats.waterCount}`,
        ]
      : [
          `🐑 羊小隅 · ${s.today} 小结`,
          `· 完成事项：${s.stats.completedTasks} 件`,
          `· 专注时长：${duration(s.stats.focusSeconds)}`,
          `· 喝水打卡：${s.stats.waterCount} 次`,
        ];
    if (todayAiDoneCount > 0) {
      lines.push(lang === 'en' ? `· AI Tasks Completed: ${todayAiDoneCount}` : `· 今日 AI 协助完成：${todayAiDoneCount} 项`);
    }
    if (s.dailyNote.trim()) {
      lines.push(`${tr(lang, '· 今日小记：', '· Note: ')}${s.dailyNote.trim()}`);
    }
    try {
      await navigator.clipboard?.writeText(lines.join('\n'));
      setCopied('daily');
      setTimeout(() => setCopied(null), 1800);
    } catch {
      // 忽略受限环境剪贴板权限错误
    }
  }

  // 2026-12-14：一键生成并复制近 7 天 Markdown 周报。
  async function copyWeeklyMarkdown() {
    const week = s.weeklyStats ?? [];
    const totalTasks = week.reduce((sum, d) => sum + d.completedTasks, 0);
    const totalFocus = week.reduce((sum, d) => sum + d.focusSeconds, 0);
    const totalWater = week.reduce((sum, d) => sum + d.waterCount, 0);
    const header = lang === 'en'
      ? [
          `## Lamby Weekly Rhythm (${week[0]?.date ?? s.today} ~ ${s.today})`,
          `- Total Focus: **${duration(totalFocus)}** · Tasks Done: **${totalTasks}** · Water: **${totalWater}**`,
          '',
          '| Date | Focus | Done | Water |',
          '| --- | ---: | ---: | ---: |',
        ]
      : [
          `## 🐑 羊小隅 · 近 7 天节律周报（${week[0]?.date ?? s.today} ~ ${s.today}）`,
          `- 累计专注：**${duration(totalFocus)}** · 完成待办：**${totalTasks} 件** · 喝水打卡：**${totalWater} 次**`,
          '',
          '| 日期 | 专注 | 完成 | 喝水 |',
          '| --- | ---: | ---: | ---: |',
        ];
    const rows = week.map(d => `| ${d.date} | ${duration(d.focusSeconds)} | ${d.completedTasks} | ${d.waterCount} |`);
    try {
      await navigator.clipboard?.writeText([...header, ...rows].join('\n'));
      setCopied('weekly');
      setTimeout(() => setCopied(null), 1800);
    } catch {
      // 忽略受限环境剪贴板权限错误
    }
  }

  return <>
    {view === 'upcoming' && <div className="quick-add-wrap"><button type="button" className="btn-sage upcoming-add-btn" onClick={() => setEditing('anniversary')}>{tr(lang, '＋ 添加节日 / 纪念日', '+ Add Celebration / Anniversary')}</button></div>}
    {view !== 'done' && view !== 'upcoming' && <form className="quick-add-wrap" onSubmit={async e => { e.preventDefault(); if (!text.trim() || busy) return; if (await send({ op: 'create_task', draft: { title: text, plannedDate: view === 'inbox' ? null : s.today, important: false, note: '', repeatRule: 'none' } })) setText(''); }}>
      <div className="quick-add-row">
        <div className="quick-add-box"><span aria-hidden="true">＋</span><input className="quick-add-input" aria-label={tr(lang, '快速新增任务', 'Quick add task')} placeholder={tr(lang, '记下要做的事，回车保存…', 'Add a task, press Enter…')} maxLength={200} value={text} onChange={e => setText(e.target.value)} /><button type="button" className="icon-btn" aria-label={tr(lang, '更多任务选项', 'More task options')} title={tr(lang, '日期、专注时长、锁屏/遮罩、纪念日', 'Date, focus timer, break protection, anniversary')} onClick={() => setEditing('new')}>⋯</button></div>
        {(view === 'today' || view === 'week') && (
          <button
            type="button"
            className="quick-focus-btn"
            aria-label={tr(lang, '快速专注', 'Quick focus')}
            title={tr(lang, `无须建任务，立即专注 ${s.settings.focusMinutes} 分钟`, `Start a ${s.settings.focusMinutes}m focus session now`)}
            disabled={busy || focusRunning}
            onClick={async () => {
              if (await send({ op: 'start_quick_focus', minutes: null, title: null })) onFocus();
            }}
          >
            ⚡ {tr(lang, '专注', 'Focus')}
          </button>
        )}
      </div>
    </form>}
    <div className="panel-body">
      {view === 'done' && (
        <div className="review-card">
          <div className="review-stats">
            <div><div className="stat-val">{s.stats.completedTasks}</div><div className="stat-lbl">{tr(lang, '今日完成', 'Done today')}</div></div>
            <div><div className="stat-val">{duration(s.stats.focusSeconds)}</div><div className="stat-lbl">{tr(lang, '今日专注', 'Focused')}</div></div>
            <div><div className="stat-val">{s.stats.waterCount}</div><div className="stat-lbl">{tr(lang, '喝水次数', 'Water')}</div></div>
          </div>
          {s.weeklyStats && s.weeklyStats.length > 0 && (() => {
            const maxFocus = Math.max(600, ...s.weeklyStats.map(d => d.focusSeconds));
            return (
              <div className="weekly-rhythm" aria-label={tr(lang, '近 7 天专注节律', '7-day focus rhythm')}>
                <div className="weekly-bars">
                  {s.weeklyStats.map(d => {
                    const pct = d.focusSeconds > 0 ? Math.max(14, Math.round((d.focusSeconds / maxFocus) * 100)) : 6;
                    const active = d.focusSeconds > 0 || d.completedTasks > 0;
                    const tip = lang === 'en'
                      ? `${d.date}: Focus ${duration(d.focusSeconds)}, Done ${d.completedTasks}, Water ${d.waterCount}`
                      : `${d.date}：专注 ${duration(d.focusSeconds)} · 完成 ${d.completedTasks} · 喝水 ${d.waterCount}`;
                    return (
                      <div className="weekly-col" key={d.date} title={tip}>
                        <div className="weekly-track">
                          <span className={`weekly-fill ${active ? 'active' : ''} ${d.date === s.today ? 'today' : ''}`} style={{ height: `${pct}%` }} />
                        </div>
                        <span className={`weekly-day ${d.date === s.today ? 'today' : ''}`}>{d.date.slice(8)}</span>
                      </div>
                    );
                  })}
                </div>
              </div>
            );
          })()}
          <textarea key={s.today} aria-label={tr(lang, '今日小记', 'Daily note')} className="daily-note-input" placeholder={tr(lang, '今日小记：写一句想留下的话…', 'Daily note: jot down a quick thought…')} maxLength={5000} rows={2} defaultValue={s.dailyNote} onBlur={e => { if (e.target.value !== s.dailyNote) void send({ op: 'save_note', text: e.target.value }); }} />
          <div className="review-actions">
            {todayAiDoneCount > 0 && <span className="review-ai-pill">{tr(lang, `AI 完成 ${todayAiDoneCount} 项`, `${todayAiDoneCount} AI done`)}</span>}
            <button type="button" className="text-button" onClick={() => void copyWeeklyMarkdown()}>{copied === 'weekly' ? tr(lang, '已复制周报 ✓', 'Weekly copied ✓') : tr(lang, '复制周报', 'Weekly MD')}</button>
            <button type="button" className="text-button" onClick={() => void copyDailySummary()}>{copied === 'daily' ? tr(lang, '已复制今日小结 ✓', 'Summary copied ✓') : tr(lang, '复制今日小结', 'Copy summary')}</button>
          </div>
        </div>
      )}
      {view === 'today' && s.settings.showAnniversaries && nearestUpcoming && <button type="button" className="upcoming-shortcut-banner" onClick={() => setView('upcoming')}>
        <span className="upcoming-shortcut-text">
          {lang === 'en'
            ? `Celebrations (${upcomingCount}) · ${nearestUpcoming.title}${nearestUpcoming.plannedDate ? ` (${daysUntilLabel(nearestUpcoming.plannedDate, s.today, lang)})` : ''}`
            : `🎉 节日与纪念（${upcomingCount}）· ${nearestUpcoming.title}${nearestUpcoming.plannedDate ? `（${daysUntilLabel(nearestUpcoming.plannedDate, s.today, lang)}）` : ''}`}
        </span>
        <span className="upcoming-shortcut-link">{tr(lang, '查看 →', 'View →')}</span>
      </button>}
      {overdue.length > 0 && <div className="overdue-banner"><span>{tr(lang, `此前未完成 (${overdue.length})`, `Overdue (${overdue.length})`)}</span><button className="overdue-action" disabled={busy} onClick={() => void send({ op: 'move_overdue' })}>{tr(lang, '普通任务移到今天', 'Move to today')}</button></div>}
      {!tasks.length && <div className="empty-state">{view === 'done' ? tr(lang, '完成的事情，会在这里留下记录。', 'Completed tasks will appear here.') : view === 'inbox' ? tr(lang, '想到什么，先记下来。', 'Capture anything on your mind.') : view === 'upcoming' ? tr(lang, '点击上方按钮添加阴历生日、阳历纪念日或节日，默认每年提前 1 天 17:00 提醒。', 'Add solar or lunar birthdays & anniversaries with automatic yearly reminders.') : view === 'week' ? tr(lang, '本周还没有安排，慢慢来。', 'Nothing scheduled for this week yet.') : tr(lang, '今天想做些什么？', 'What would you like to focus on today?')}</div>}
      <div className="task-list">{tasks.map((task, index) => <div key={task.id}>
        {(view === 'week' || view === 'done' || view === 'upcoming') && (index === 0 || (view === 'done' ? tasks[index - 1].completedDate !== task.completedDate : tasks[index - 1].plannedDate !== task.plannedDate)) && <div className="date-group">{dateLabel(view === 'done' ? task.completedDate : task.plannedDate, s.today, lang)}{view === 'upcoming' && task.plannedDate && daysUntilLabel(task.plannedDate, s.today, lang) ? ` · ${daysUntilLabel(task.plannedDate, s.today, lang)}` : ''}</div>}
        {view === 'today' && (index === 0 || !!tasks[index - 1].ruleId !== !!task.ruleId) && <div className="list-caption">{task.ruleId ? tr(lang, '固定计划', 'Routines') : tr(lang, '其他待办', 'Tasks')}</div>}
        {view === 'inbox' && tasks.some(t => !!t.plannedDate) && (index === 0 || !!tasks[index - 1].plannedDate !== !!task.plannedDate) && <div className="list-caption">{task.plannedDate ? tr(lang, '本周之后（到周自动移入本周）', 'Later (auto-moves to Week)') : tr(lang, '未定日期', 'Unscheduled')}</div>}
        <div className={`task-item ${task.completedAt ? 'done' : ''}`}>
          <button className="task-check" aria-label={`${task.completedAt ? tr(lang, '撤销完成', 'Mark incomplete') : tr(lang, '完成', 'Complete')}${lang === 'en' ? ': ' : '：'}${task.title}`} disabled={busy} onClick={() => void send({ op: 'toggle_task', id: task.id })}>{task.completedAt ? '✓' : ''}</button>
          <button className="task-content" title={task.title} onClick={() => setEditing(task)}><span className="task-title-row">{task.important && <span className="star-dot">★</span>}<span className="task-title">{task.title}</span></span><span className="task-meta"><span>{task.ruleId ? `${s.routines.days.find(d => d.taskId === task.id)?.time ?? ''} · ${tr(lang, '固定计划', 'Routine')}` : task.repeatRule === 'yearly' ? (task.calendar === 'lunar' ? `${tr(lang, '阴历', 'Lunar')} ${lunarLabel(task.lunarMonth, task.lunarDay, lang)} · ${task.plannedDate ?? ''}` : `${tr(lang, '阳历', 'Solar')} · ${task.plannedDate?.slice(5) ?? ''}`) : dateLabel(task.plannedDate, s.today, lang)}</span>{task.repeatRule !== 'none' && task.repeatRule !== 'yearly' && <span>↻</span>}{task.focusMinutes && <span>· {task.focusMinutes}m</span>}{task.breakMinutes && <span>· {tr(lang, `休${task.breakMinutes}m`, `break ${task.breakMinutes}m`)}</span>}{task.focusEndAction === 'lock_screen' && <span>· {tr(lang, '锁屏', 'Lock')}</span>}{task.focusEndAction === 'overlay' && <span>· {tr(lang, '休屏遮罩', 'Overlay')}</span>}{task.remindDaysBefore !== null && task.remindDaysBefore !== undefined && task.remindTime && <span>· {task.remindDaysBefore === 0 ? tr(lang, '当天', 'Same day') : tr(lang, `提前${task.remindDaysBefore}天`, `${task.remindDaysBefore}d before`)} {task.remindTime}</span>}{task.focusSeconds > 0 && <span>· {tr(lang, `已专注 ${duration(task.focusSeconds)}`, `focused ${duration(task.focusSeconds)}`)}</span>}</span></button>
          <div className="sp-card-actions">
            {!task.completedAt && <button type="button" className="focus-trigger" aria-label={`${tr(lang, '专注', 'Focus')}${lang === 'en' ? ': ' : '：'}${task.title}`} disabled={busy || focusRunning} onClick={async () => { if (await send({ op: 'start_focus', taskId: task.id })) onFocus(); }}>▶ {tr(lang, '专注', 'Focus')}</button>}
            <button type="button" className="sp-edit-btn" aria-label={`${tr(lang, '编辑', 'Edit')}${lang === 'en' ? ': ' : '：'}${task.title}`} title={tr(lang, '编辑', 'Edit')} onClick={() => setEditing(task)}>✎</button>
          </div>
        </div>
      </div>)}</div>
    </div>
    <footer className="panel-footer"><span>{lang === 'en' ? `Focus ${duration(s.stats.focusSeconds)} · Water ${s.stats.waterCount}` : `今日专注 ${duration(s.stats.focusSeconds)} · 喝水 ${s.stats.waterCount} 次`}</span><div className="footer-links">{view !== 'upcoming' && s.settings.showAnniversaries && <button className="footer-link" onClick={() => setView('upcoming')}>{tr(lang, '节日与纪念', 'Events')}{upcomingCount > 0 ? `(${upcomingCount})` : ''}</button>}<button className="footer-link" onClick={() => setView('done')}>{tr(lang, '今日回顾', 'Review')}</button></div></footer>
  </>;
}
