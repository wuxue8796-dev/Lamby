// 2026-12-03：固定计划卡片新增一步打卡勾选圆圈，无需跳转二级页即可直接标记今日完成/撤销。
// 2026-12-01：子页面统一接入 SubpageHeader 返回头与 sp-form 表单规范。
// 2026-12-01：固定计划页去除底部重复的「今天的计划」，记录视图独立切换，卡片内展示今日状态角标。
// 2026-11-30：模板编辑与单日记录分开，暂停计划后历史仍可查看。
import {useRef,useState} from 'react';
import type {Snapshot,Send,RoutineDraft,RoutinePlan,RoutineDay} from '../lib/types';
import {DatePicker} from './DatePicker';
import {SubpageHeader} from './SubpageHeader';
import {TimePicker} from './TimePicker';
import {dateLabel} from '../lib/format';
const statusLabels={completed:'已完成',skipped:'已跳过',pending:'待完成',unrecorded:'未记录',scheduled:'已安排'};
export function RoutineDayEditor({day,send,onClose}:{day:RoutineDay;send:Send;onClose:()=>void}){
 const form=useRef<HTMLFormElement>(null);
 const [time,setTime]=useState(day.time);const [saving,setSaving]=useState(false);
 async function save(status:'pending'|'skipped'|'completed'){if(saving||!form.current?.reportValidity())return;setSaving(true);if(await send({op:'routine_day',id:day.ruleId,date:day.date,status,time}))onClose();setSaving(false);}
 return <form ref={form} className="task-editor" onSubmit={e=>{e.preventDefault();void save('pending');}}>
  <SubpageHeader title="这一天的记录" onBack={onClose}/>
  <div className="sp-form">
   <h3 className="full-title">{day.title}</h3>
   <p className="helper">{day.date} · {statusLabels[day.status]}</p>
   <TimePicker label="当天时间" value={time} onChange={setTime}/>
   <div className="sp-actions">
    <button type="button" className="btn-ghost" disabled={saving} onClick={()=>void save('skipped')}>跳过这天</button>
    <button type="button" className="btn-sage sp-submit-btn" disabled={saving} onClick={()=>void save('completed')}>记为完成</button>
   </div>
   <button type="submit" className="text-button" disabled={saving}>保存时间 · 设为待完成</button>
  </div>
 </form>;
}
function RoutineEditor({plan,today,send,onClose}:{plan?:RoutinePlan;today:string;send:Send;onClose:()=>void}){
 const [draft,setDraft]=useState<RoutineDraft>(plan?.draft??{title:'',note:'',startDate:today,time:'20:00',weekdays:[1,2,3,4,5,6,7],focusMinutes:25,remind:true,active:true});const [saving,setSaving]=useState(false);
 function patch(v:Partial<RoutineDraft>){setDraft(d=>({...d,...v}));}
 return <form className="task-editor" aria-label="编辑固定计划" onSubmit={async e=>{e.preventDefault();if(saving)return;setSaving(true);if(await send({op:'save_routine',id:plan?.id??null,draft}))onClose();setSaving(false);}}>
  <SubpageHeader title={plan?'调整固定计划':'坚持一件小事'} onBack={onClose}/>
  <div className="sp-form">
   <input className="sp-input" autoFocus aria-label="计划名称" placeholder="例如：更新小说" required maxLength={200} value={draft.title} onChange={e=>patch({title:e.target.value})}/>
   <DatePicker label="开始日期" value={draft.startDate} today={today} clearable={false} onChange={v=>patch({startDate:v??today})}/>
   <TimePicker label="计划时间" value={draft.time} onChange={v=>patch({time:v})}/>
   <div className="field-caption">重复日期</div>
   <div className="day-presets"><button type="button" className="text-button" onClick={()=>patch({weekdays:[1,2,3,4,5,6,7]})}>每天</button><button type="button" className="text-button" onClick={()=>patch({weekdays:[1,2,3,4,5]})}>工作日</button></div>
   <div className="weekday-options">{['一','二','三','四','五','六','日'].map((d,i)=><button key={d} type="button" aria-label={`星期${d}`} aria-pressed={draft.weekdays.includes(i+1)} onClick={()=>patch({weekdays:draft.weekdays.includes(i+1)?draft.weekdays.filter(v=>v!==i+1):[...draft.weekdays,i+1]})}>{d}</button>)}</div>
   <label className="sp-field-row"><span>专注分钟</span><input className="sp-input" aria-label="计划专注分钟" type="number" required min={1} max={240} value={draft.focusMinutes} onChange={e=>patch({focusMinutes:e.target.valueAsNumber})}/></label>
   <label className="sp-check-label"><input type="checkbox" checked={draft.remind} onChange={e=>patch({remind:e.target.checked})}/>到时间提醒我</label>
   <textarea className="sp-textarea" aria-label="计划说明" placeholder="要坚持做什么、做到什么程度…" maxLength={5000} rows={3} value={draft.note} onChange={e=>patch({note:e.target.value})}/>
   <div className="sp-actions"><button type="button" className="btn-ghost" onClick={onClose}>取消</button><button className="btn-sage sp-submit-btn" type="submit" disabled={saving||!draft.title.trim()||!draft.weekdays.length}>{saving?'正在保存…':'保存计划'}</button></div>
  </div>
 </form>;
}
export function RoutinePanel({snapshot:s,send,busy}:{snapshot:Snapshot;send:Send;busy:boolean}){
 const [editing,setEditing]=useState<RoutinePlan|'new'|null>(null);const [day,setDay]=useState<RoutineDay|null>(null);const [history,setHistory]=useState(false);
 if(editing)return <RoutineEditor key={editing==='new'?'new':editing.id} plan={editing==='new'?undefined:editing} today={s.today} send={send} onClose={()=>setEditing(null)}/>;
 if(day)return <RoutineDayEditor key={`${day.ruleId}:${day.date}`} day={day} send={send} onClose={()=>setDay(null)}/>;
 // 2026-12-01：查看记录整页展示近两周单日实例，接入统一 SubpageHeader 返回计划列表。
 if(history){
  const records=s.routines.days.filter(d=>d.date<=s.today);
  return <div className="feature-body">
   <SubpageHeader title="近两周记录" onBack={()=>setHistory(false)}/>
   {!records.length&&<div className="empty-state">近两周还没有计划记录</div>}
   {records.map(d=><button type="button" className="day-record" key={`${d.ruleId}:${d.date}`} onClick={()=>setDay(d)}><span><strong>{d.title}</strong><small>{dateLabel(d.date,s.today)} · {d.time}</small></span><span className={`status-badge ${d.status}`}>{statusLabels[d.status]}</span></button>)}
  </div>;
 }
 // 2026-12-01：今日状态直接复用后端快照 days（单一取值入口），避免前端自行推算排期。
 const todayMap=new Map(s.routines.days.filter(d=>d.date===s.today).map(d=>[d.ruleId,d]));
 return <div className="feature-body">
  <div className="section-title">
   <span>每天，留一点进展</span>
   <span className="routine-header-actions">
    <button type="button" className="text-button" onClick={()=>setHistory(true)}>查看记录</button>
    <button type="button" className="btn-sage" onClick={()=>setEditing('new')}>＋ 新计划</button>
   </span>
  </div>
  {!s.routines.plans.length&&<div className="empty-state">从一件想坚持的事开始</div>}
  {s.routines.plans.map(p=>{
   const todayDay=todayMap.get(p.id);
   const isDone=todayDay?.status==='completed';
   return <div className={`routine-card ${p.draft.active?'':'paused'}`} key={p.id}>
    <div className="routine-card-head">
     {todayDay&&<button type="button" className={`task-check routine-quick-check ${isDone?'done':''}`} aria-label={`${isDone?'撤销今日打卡':'今日一键打卡'}：${p.draft.title}`} title={isDone?'撤销今日完成':'一键打卡完成'} disabled={busy} onClick={()=>void send({op:'routine_day',id:todayDay.ruleId,date:todayDay.date,status:isDone?'pending':'completed',time:todayDay.time})}>{isDone?'✓':''}</button>}
     <button type="button" className="plain-content" title={p.draft.title} onClick={()=>setEditing(p)}>
      <strong>{p.draft.title}</strong>
      <span className="helper">{p.draft.time} · 每周 {p.draft.weekdays.map(d=>['一','二','三','四','五','六','日'][d-1]).join('、')} · {p.draft.focusMinutes} 分钟</span>
     </button>
     {todayDay&&<button type="button" className={`status-badge status-trigger ${todayDay.status}`} title="调整今天的记录" onClick={()=>setDay(todayDay)}>今日{statusLabels[todayDay.status]}</button>}
    </div>
    <div className="routine-progress">
     <span>本周 {p.completed}/{p.expected} 完成 · {p.skipped} 跳过</span>
     <button type="button" className="text-button" title={p.draft.active?'明日起暂停':'明日起恢复'} disabled={busy} onClick={()=>void send({op:'save_routine',id:p.id,draft:{...p.draft,active:!p.draft.active}})}>{p.draft.active?'暂停':'恢复'}</button>
    </div>
    <progress max={Math.max(1,p.expected)} value={p.completed} aria-label={`${p.draft.title}本周完成进度`}/>
   </div>;
  })}
 </div>;
}
