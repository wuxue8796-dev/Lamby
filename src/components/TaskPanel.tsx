// 2026-12-03：新增「⚡ 快速专注」一键无任务专注入口与今日回顾「复制小结」按钮。
// 2026-12-01：今日视图常驻「节日与纪念」直达入口，支持阴历/阳历纪念日清晰展示与保存后自动定位。
// 2026-12-01：主列表卡片右侧新增轻量编辑入口，点击标题或编辑按钮均可进入编辑。
// 2026-11-30：按后端返回的视图列表展示任务，避免前端重复实现日期口径。
import { useState } from 'react';
import type { Snapshot, Send, Task, View } from '../lib/types';
import { dateLabel, daysUntilLabel, duration, lunarLabel } from '../lib/format';
import { RoutineDayEditor } from './RoutinePanel';
import { TaskEditor } from './TaskEditor';

export function TaskPanel({ snapshot: s, send, busy, onFocus, view, onViewChange: setView }: { snapshot: Snapshot; send: Send; busy: boolean; onFocus: () => void; view: View; onViewChange: (view: View) => void }) {
  const [text, setText] = useState('');
  const [editing, setEditing] = useState<Task | 'new' | 'anniversary' | null>(null);
  const [copied, setCopied] = useState(false);
  const taskMap = new Map(s.tasks.map(t => [t.id, t]));
  const tasks = s.views[view].map(id => taskMap.get(id)).filter((t): t is Task => !!t);
  const overdue = view === 'today' ? tasks.filter(t => t.plannedDate && t.plannedDate < s.today) : [];
  const upcomingCount = s.views.upcoming.length;
  const nearestUpcoming = upcomingCount > 0 ? taskMap.get(s.views.upcoming[0]) ?? null : null;
  const focusRunning = Boolean(s.focus && s.focus.phase !== 'finished');

  if (editing && editing !== 'new' && editing !== 'anniversary' && editing.ruleId) {
    const day = s.routines.days.find(d => d.taskId === editing.id);
    if (day) return <RoutineDayEditor key={editing.id} day={day} send={send} onClose={() => setEditing(null)} />;
  }
  if (editing) {
    return (
      <TaskEditor
        key={typeof editing === 'string' ? editing : editing.id}
        task={typeof editing === 'string' ? undefined : editing}
        preset={editing === 'anniversary' ? 'anniversary' : 'task'}
        inbox={view === 'inbox'}
        today={s.today}
        defaultFocusMinutes={s.settings.focusMinutes}
        defaultBreakMinutes={s.settings.breakMinutes}
        defaultFocusEndAction={s.settings.focusEndAction}
        send={send}
        onClose={savedAnniversary => { setEditing(null); if (savedAnniversary) setView('upcoming'); }}
      />
    );
  }

  async function copyDailySummary() {
    const lines = [
      `🐑 羊小隅 · ${s.today} 小结`,
      `· 完成事项：${s.stats.completedTasks} 件`,
      `· 专注时长：${duration(s.stats.focusSeconds)}`,
      `· 喝水打卡：${s.stats.waterCount} 次`,
    ];
    if (s.dailyNote.trim()) {
      lines.push(`· 今日小记：${s.dailyNote.trim()}`);
    }
    try {
      await navigator.clipboard?.writeText(lines.join('\n'));
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      // 忽略受限环境剪贴板权限错误
    }
  }

  return <>
    {view === 'upcoming' && <div className="quick-add-wrap"><button type="button" className="btn-sage upcoming-add-btn" onClick={() => setEditing('anniversary')}>＋ 添加节日 / 纪念日</button></div>}
    {view !== 'done' && view !== 'upcoming' && <form className="quick-add-wrap" onSubmit={async e => { e.preventDefault(); if (!text.trim() || busy) return; if (await send({ op: 'create_task', draft: { title: text, plannedDate: view === 'inbox' ? null : s.today, important: false, note: '', repeatRule: 'none' } })) setText(''); }}>
      <div className="quick-add-row">
        <div className="quick-add-box"><span aria-hidden="true">＋</span><input className="quick-add-input" aria-label="快速新增任务" placeholder="记下要做的事，回车保存…" maxLength={200} value={text} onChange={e => setText(e.target.value)} /><button type="button" className="icon-btn" aria-label="更多任务选项" title="日期、专注时长、锁屏/遮罩、纪念日" onClick={() => setEditing('new')}>⋯</button></div>
        {(view === 'today' || view === 'week') && (
          <button
            type="button"
            className="quick-focus-btn"
            aria-label="快速专注"
            title={`无须建任务，立即专注 ${s.settings.focusMinutes} 分钟`}
            disabled={busy || focusRunning}
            onClick={async () => {
              if (await send({ op: 'start_quick_focus', minutes: null, title: null })) onFocus();
            }}
          >
            ⚡ 专注
          </button>
        )}
      </div>
    </form>}
    <div className="panel-body">
      {view === 'done' && <div className="review-card"><div className="review-stats"><div><div className="stat-val">{s.stats.completedTasks}</div><div className="stat-lbl">今日完成</div></div><div><div className="stat-val">{duration(s.stats.focusSeconds)}</div><div className="stat-lbl">今日专注</div></div><div><div className="stat-val">{s.stats.waterCount}</div><div className="stat-lbl">喝水次数</div></div></div><textarea key={s.today} aria-label="今日小记" className="daily-note-input" placeholder="今日小记：写一句想留下的话…" maxLength={5000} rows={2} defaultValue={s.dailyNote} onBlur={e => { if (e.target.value !== s.dailyNote) void send({ op: 'save_note', text: e.target.value }); }} /><div className="review-actions"><button type="button" className="text-button" onClick={() => void copyDailySummary()}>{copied ? '已复制今日小结 ✓' : '复制今日小结'}</button></div></div>}
      {view === 'today' && s.settings.showAnniversaries && nearestUpcoming && <button type="button" className="upcoming-shortcut-banner" onClick={() => setView('upcoming')}>
        <span className="upcoming-shortcut-text">🎉 节日与纪念（{upcomingCount}）· {nearestUpcoming.title}{nearestUpcoming.plannedDate ? `（${daysUntilLabel(nearestUpcoming.plannedDate, s.today)}）` : ''}</span>
        <span className="upcoming-shortcut-link">查看 →</span>
      </button>}
      {overdue.length > 0 && <div className="overdue-banner"><span>此前未完成 ({overdue.length})</span><button className="overdue-action" disabled={busy} onClick={() => void send({ op: 'move_overdue' })}>普通任务移到今天</button></div>}
      {!tasks.length && <div className="empty-state">{view === 'done' ? '完成的事情，会在这里留下记录。' : view === 'inbox' ? '想到什么，先记下来。' : view === 'upcoming' ? '点击上方按钮添加阴历生日、阳历纪念日或节日，默认每年提前 1 天 17:00 提醒。' : view === 'week' ? '本周还没有安排，慢慢来。' : '今天想做些什么？'}</div>}
      <div className="task-list">{tasks.map((task, index) => <div key={task.id}>
        {(view === 'week' || view === 'done' || view === 'upcoming') && (index === 0 || (view === 'done' ? tasks[index - 1].completedDate !== task.completedDate : tasks[index - 1].plannedDate !== task.plannedDate)) && <div className="date-group">{dateLabel(view === 'done' ? task.completedDate : task.plannedDate, s.today)}{view === 'upcoming' && task.plannedDate && daysUntilLabel(task.plannedDate, s.today) ? ` · ${daysUntilLabel(task.plannedDate, s.today)}` : ''}</div>}
        {view === 'today' && (index === 0 || !!tasks[index - 1].ruleId !== !!task.ruleId) && <div className="list-caption">{task.ruleId ? '固定计划' : '其他待办'}</div>}
        {view === 'inbox' && tasks.some(t => !!t.plannedDate) && (index === 0 || !!tasks[index - 1].plannedDate !== !!task.plannedDate) && <div className="list-caption">{task.plannedDate ? '本周之后（到周自动移入本周）' : '未定日期'}</div>}
        <div className={`task-item ${task.completedAt ? 'done' : ''}`}>
          <button className="task-check" aria-label={`${task.completedAt ? '撤销完成' : '完成'}：${task.title}`} disabled={busy} onClick={() => void send({ op: 'toggle_task', id: task.id })}>{task.completedAt ? '✓' : ''}</button>
          <button className="task-content" title={task.title} onClick={() => setEditing(task)}><span className="task-title-row">{task.important && <span className="star-dot">★</span>}<span className="task-title">{task.title}</span></span><span className="task-meta"><span>{task.ruleId ? `${s.routines.days.find(d => d.taskId === task.id)?.time ?? ''} · 固定计划` : task.repeatRule === 'yearly' ? (task.calendar === 'lunar' ? `阴历 ${lunarLabel(task.lunarMonth, task.lunarDay)} · ${task.plannedDate ?? ''}` : `阳历 · ${task.plannedDate?.slice(5) ?? ''}`) : dateLabel(task.plannedDate, s.today)}</span>{task.repeatRule !== 'none' && task.repeatRule !== 'yearly' && <span>↻</span>}{task.focusMinutes && <span>· {task.focusMinutes}m</span>}{task.breakMinutes && <span>· 休{task.breakMinutes}m</span>}{task.focusEndAction === 'lock_screen' && <span>· 锁屏</span>}{task.focusEndAction === 'overlay' && <span>· 休屏遮罩</span>}{task.remindDaysBefore !== null && task.remindDaysBefore !== undefined && task.remindTime && <span>· {task.remindDaysBefore === 0 ? '当天' : `提前${task.remindDaysBefore}天`} {task.remindTime}</span>}{task.focusSeconds > 0 && <span>· 已专注 {duration(task.focusSeconds)}</span>}</span></button>
          <div className="sp-card-actions">
            {!task.completedAt && <button type="button" className="focus-trigger" aria-label={`专注：${task.title}`} disabled={busy || focusRunning} onClick={async () => { if (await send({ op: 'start_focus', taskId: task.id })) onFocus(); }}>▶ 专注</button>}
            <button type="button" className="sp-edit-btn" aria-label={`编辑：${task.title}`} title="编辑" onClick={() => setEditing(task)}>✎</button>
          </div>
        </div>
      </div>)}</div>
    </div>
    <footer className="panel-footer"><span>今日专注 {duration(s.stats.focusSeconds)} · 喝水 {s.stats.waterCount} 次</span><div className="footer-links">{view !== 'upcoming' && s.settings.showAnniversaries && <button className="footer-link" onClick={() => setView('upcoming')}>节日与纪念{upcomingCount > 0 ? `(${upcomingCount})` : ''}</button>}<button className="footer-link" onClick={() => setView('done')}>今日回顾</button></div></footer>
  </>;
}
