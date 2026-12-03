// 2026-12-03：英文翻卡复习新增键盘快捷键（Space/Enter 揭晓，1/2/3 自评，R 朗读），提升桌面复习流畅度。
// 2026-12-01：子页面统一接入 SubpageHeader 返回头与 sp-form 表单规范。
// 2026-12-01：按原型方案一重构英文页，提醒设置与复习记录归位到复习卡，低频项收纳至更多菜单。
// 2026-11-30：词库与有限队列复习分离，必须先揭晓再评分，防止连续误触。
import {useCallback,useEffect,useRef,useState} from 'react';
import type {Snapshot,Send,Word,WordDraft} from '../lib/types';
import {speak} from '../lib/api';
import {SubpageHeader} from './SubpageHeader';
import {TimePicker} from './TimePicker';
import {clock,dateLabel} from '../lib/format';
function WordEditor({word,send,onClose}:{word?:Word;send:Send;onClose:()=>void}){
 const [draft,setDraft]=useState<WordDraft>(word?.draft??{text:'',meaning:'',example:'',tag:''});const [saving,setSaving]=useState(false);
 function patch(d:Partial<WordDraft>){setDraft(v=>({...v,...d}));}
 return <form className="task-editor" onSubmit={async e=>{e.preventDefault();if(saving)return;setSaving(true);if(await send({op:'save_word',id:word?.id??null,draft}))onClose();setSaving(false);}}>
  <SubpageHeader title={word?'编辑词条':'收录一句英文'} onBack={onClose} action={word?<button type="button" className="sp-sec-action" disabled={saving} onClick={async()=>{if(await send({op:'archive_word',id:word.id,archived:!word.archived}))onClose();}}>{word.archived?'恢复':'归档'}</button>:undefined}/>
  <div className="sp-form">
   <label className="sp-field-row"><span>单词或短语</span><input className="sp-input" aria-label="英文" placeholder="例如：serendipity" autoFocus required maxLength={200} value={draft.text} onChange={e=>patch({text:e.target.value})}/></label>
   <textarea className="sp-textarea" required aria-label="中文释义" placeholder="用自己的话记下意思" rows={2} maxLength={2000} value={draft.meaning} onChange={e=>patch({meaning:e.target.value})}/>
   <textarea className="sp-textarea" aria-label="英文例句" placeholder="例句（可选）" rows={2} maxLength={3000} value={draft.example} onChange={e=>patch({example:e.target.value})}/>
   <label className="sp-field-row"><span>标签</span><input className="sp-input" aria-label="词条标签" placeholder="例如：小说 / 日常" maxLength={100} value={draft.tag} onChange={e=>patch({tag:e.target.value})}/></label>
   <div className="sp-actions"><button className="btn-sage sp-submit-btn" type="submit" disabled={saving||!draft.text.trim()||!draft.meaning.trim()}>保存词条</button></div>
  </div>
 </form>;
}
export function VocabularyPanel({snapshot:s,send,busy,onError}:{snapshot:Snapshot;send:Send;busy:boolean;onError:(e:string)=>void}){
 const v=s.vocabulary;const [editing,setEditing]=useState<Word|'new'|null>(null);const [mode,setMode]=useState<'library'|'review'|'import'|'settings'|'history'>('library');const [search,setSearch]=useState('');const [archived,setArchived]=useState(false);const [text,setText]=useState('');const [queue,setQueue]=useState<string[]>([]);const [revealed,setRevealed]=useState(false);const [prefs,setPrefs]=useState(v.preferences);const [working,setWorking]=useState(false);const [menuOpen,setMenuOpen]=useState(false);
 const menuRef=useRef<HTMLDivElement>(null);const moreBtnRef=useRef<HTMLButtonElement>(null);
 // 2026-12-01：更多菜单支持点击外部关闭，避免遮挡列表。
 useEffect(()=>{if(!menuOpen)return;const outside=(event:PointerEvent)=>{if(!menuRef.current?.contains(event.target as Node))setMenuOpen(false);};document.addEventListener('pointerdown',outside);return ()=>document.removeEventListener('pointerdown',outside);},[menuOpen]);
 const say=useCallback(async (value:string)=>{try{await speak(value);}catch(e){onError(String(e));}},[onError]);
 const gradeCurrentWord=useCallback(async (wordId:string,grade:'forget'|'fuzzy'|'remember')=>{
  if(busy||working)return;
  setWorking(true);
  if(await send({op:'review_word',id:wordId,grade})){setQueue(q=>q.slice(1));setRevealed(false);}
  setWorking(false);
 },[busy,send,working]);
 const currentReviewWord=mode==='review'?v.words.find(w=>w.id===queue[0]):undefined;
 // 2026-12-03：翻卡复习快捷键（Space/Enter 揭晓，1 忘记 / 2 模糊 / 3 记住，R 朗读）。
 useEffect(()=>{
  if(mode!=='review'||!currentReviewWord)return;
  const onKeyDown=(e:KeyboardEvent)=>{
   if(e.metaKey||e.ctrlKey||e.altKey)return;
   const target=e.target as HTMLElement|null;
   if(target&&(target.tagName==='INPUT'||target.tagName==='TEXTAREA'))return;
   if(e.key==='r'||e.key==='R'){e.preventDefault();void say(currentReviewWord.draft.text);return;}
   if(!revealed&&(e.code==='Space'||e.key===' '||e.key==='Enter')){e.preventDefault();setRevealed(true);return;}
   if(revealed){
    if(e.key==='1'){e.preventDefault();void gradeCurrentWord(currentReviewWord.id,'forget');}
    else if(e.key==='2'){e.preventDefault();void gradeCurrentWord(currentReviewWord.id,'fuzzy');}
    else if(e.key==='3'){e.preventDefault();void gradeCurrentWord(currentReviewWord.id,'remember');}
   }
  };
  window.addEventListener('keydown',onKeyDown);
  return ()=>window.removeEventListener('keydown',onKeyDown);
 },[mode,currentReviewWord,revealed,gradeCurrentWord,say]);
 function review(){setMenuOpen(false);setQueue(v.due.slice(0,v.preferences.batchSize));setRevealed(false);setMode('review');}
 if(editing)return <WordEditor key={editing==='new'?'new':editing.id} word={editing==='new'?undefined:editing} send={send} onClose={()=>setEditing(null)}/>;
 if(mode==='review'){
 const word=currentReviewWord;return <div className="feature-body"><SubpageHeader title="复习词条" onBack={()=>setMode('library')}/>{word?<div className="flashcard"><div className="eyebrow">还剩 {queue.length} 个</div><h2>{word.draft.text}</h2><button className="pronounce" aria-label="朗读英文" onClick={()=>void say(word.draft.text)}>♬ 听发音</button>{revealed?<><p className="word-meaning">{word.draft.meaning}</p>{word.draft.example&&<p className="word-example">{word.draft.example}</p>}<div className="grade-buttons">{([['forget','忘记','10 分钟后'],['fuzzy','模糊','1 小时后'],['remember','记住','延长间隔']] as const).map(([grade,label,hint])=><button aria-label={label} className={grade==='remember'?'btn-sage':'btn-ghost'} key={grade} disabled={busy||working} onClick={()=>void gradeCurrentWord(word.id,grade)}>{label}<small>{hint}</small></button>)}</div><p className="kbd-hint">快捷键：1 忘记 · 2 模糊 · 3 记住 · R 朗读</p></>:<><button className="btn-sage reveal-button" onClick={()=>setRevealed(true)}>查看释义</button><p className="kbd-hint">快捷键：Space 查看释义 · R 朗读</p></>}</div>:<div className="empty-state">这一组复习完成啦<button className="btn-ghost" onClick={()=>setMode('library')}>回到词库</button></div>}</div>;
 }
 if(mode==='import')return <form className="task-editor" onSubmit={async e=>{e.preventDefault();setWorking(true);if(await send({op:'import_words',text})){setText('');setMode('library');}setWorking(false);}}><SubpageHeader title="批量收录" onBack={()=>setMode('library')}/><div className="sp-form"><textarea className="sp-textarea" aria-label="批量英文词条" placeholder={'英文\t释义\t例句（可选）\t标签（可选）\nhabit\t习惯\nkeep going\t坚持下去'} rows={6} required value={text} onChange={e=>setText(e.target.value)}/><div className="sp-actions"><button className="btn-sage sp-submit-btn" disabled={working||!text.trim()} type="submit">收录词条</button></div></div></form>;
 if(mode==='settings')return <form className="task-editor" onSubmit={async e=>{e.preventDefault();setWorking(true);if(await send({op:'save_review_preferences',preferences:prefs}))setMode('library');setWorking(false);}}><SubpageHeader title="复习提醒设置" onBack={()=>setMode('library')}/><div className="sp-form"><label className="sp-check-label"><input type="checkbox" checked={prefs.enabled} onChange={e=>setPrefs(p=>({...p,enabled:e.target.checked}))}/>开启复习提醒</label><label className="sp-field-row"><span>间隔分钟</span><input className="sp-input" required type="number" min={10} max={1440} value={prefs.intervalMinutes} onChange={e=>setPrefs(p=>({...p,intervalMinutes:e.target.valueAsNumber}))}/></label><TimePicker label="复习开始" value={prefs.start} onChange={start=>setPrefs(p=>({...p,start}))}/><TimePicker label="复习结束" value={prefs.end} onChange={end=>setPrefs(p=>({...p,end}))}/><label className="sp-field-row"><span>每天最多提醒</span><input className="sp-input" required type="number" min={1} max={20} value={prefs.dailyLimit} onChange={e=>setPrefs(p=>({...p,dailyLimit:e.target.valueAsNumber}))}/></label><label className="sp-field-row"><span>每组词数</span><input className="sp-input" required type="number" min={1} max={10} value={prefs.batchSize} onChange={e=>setPrefs(p=>({...p,batchSize:e.target.valueAsNumber}))}/></label><div className="sp-actions"><button className="btn-sage sp-submit-btn" disabled={working} type="submit">保存设置</button></div></div></form>;
 if(mode==='history')return <div className="feature-body"><SubpageHeader title="复习记录" onBack={()=>setMode('library')}/>{!v.history.length&&<div className="empty-state">暂无复习记录</div>}{[...v.history].sort((a,b)=>b.at.localeCompare(a.at)).map(r=><div className="day-record" key={r.id}><span><strong>{v.words.find(w=>w.id===r.wordId)?.draft.text??r.wordId}</strong><small>{dateLabel(r.at.slice(0,10),s.today)} {clock(r.at)}</small></span><span className={`status-badge ${r.grade==='remember'?'completed':r.grade==='fuzzy'?'fuzzy':''}`}>{{forget:'忘记',fuzzy:'模糊',remember:'记住'}[r.grade]}</span></div>)}</div>;
 const words=v.words.filter(w=>w.archived===archived&&`${w.draft.text} ${w.draft.meaning} ${w.draft.tag}`.toLowerCase().includes(search.toLowerCase()));
 // 2026-12-01：方案一主视图——提醒设置与复习记录归位复习卡片，批量/记录/归档/设置收纳进更多菜单。
 return <div className="feature-body">
  <div className="vocab-summary">
   <button type="button" className="vocab-bell-btn" aria-label="复习提醒设置" title="复习提醒设置" onClick={()=>{setMenuOpen(false);setPrefs(v.preferences);setMode('settings');}}>🔔</button>
   <div className="vocab-summary-top">
    <strong className="vocab-review-num">{v.due.length}</strong>
    <span className="vocab-review-sub">待复习 ·</span>
    <button type="button" className="vocab-review-link" onClick={()=>{setMenuOpen(false);setMode('history');}}>今日已复习 {v.reviewedToday} ›</button>
   </div>
   <button type="button" className="btn-sage vocab-start-btn" disabled={!v.due.length} onClick={review}>开始复习</button>
  </div>
  <div className="vocab-sec-head">
   {archived?<span className="vocab-sec-title-group"><span className="vocab-sec-title">已归档</span><button type="button" className="text-button" onClick={()=>setArchived(false)}>返回在学</button></span>:<span className="vocab-sec-title">我的英文</span>}
   <div ref={menuRef} className="vocab-head-actions" onKeyDown={event=>{if(event.key==='Escape'&&menuOpen){event.preventDefault();event.stopPropagation();setMenuOpen(false);moreBtnRef.current?.focus();}}}>
    <button type="button" className="vocab-add-btn" onClick={()=>{setMenuOpen(false);setEditing('new');}}>＋ 收录</button>
    <button ref={moreBtnRef} type="button" className="vocab-more-btn" aria-label="更多操作" title="更多操作" aria-haspopup="menu" aria-expanded={menuOpen} onClick={()=>setMenuOpen(o=>!o)}>⋯</button>
    {menuOpen&&<div className="vocab-dropdown" role="menu" aria-label="词库更多操作">
     <button type="button" role="menuitem" className="vocab-drop-item" onClick={()=>{setMenuOpen(false);setMode('import');}}>📥 批量收录</button>
     <button type="button" role="menuitem" className="vocab-drop-item" onClick={()=>{setMenuOpen(false);setMode('history');}}>🕒 复习记录</button>
     <button type="button" role="menuitem" className="vocab-drop-item" onClick={()=>{setMenuOpen(false);setArchived(a=>!a);}}>{archived?'📚 返回在学':'📦 已归档'}</button>
     <button type="button" role="menuitem" className="vocab-drop-item" onClick={()=>{setMenuOpen(false);setPrefs(v.preferences);setMode('settings');}}>🔔 提醒设置</button>
    </div>}
   </div>
  </div>
  <div className="vocab-search"><span className="vocab-search-icon" aria-hidden="true">🔍</span><input aria-label="搜索英文词库" placeholder="搜索英文、释义或标签" value={search} onChange={e=>setSearch(e.target.value)}/></div>
  {!words.length&&<div className="empty-state vocab-empty">{search?'还没有找到这个词':archived?'还没有已归档的英文':'把遇见的英文，放在这里'}</div>}
  {words.map(w=><button type="button" className="word-row" key={w.id} onClick={()=>setEditing(w)} title={`${w.draft.text} · ${w.draft.meaning}`}><span><strong>{w.draft.text}</strong><small>{w.draft.meaning}</small></span><span className="status-badge">{w.archived?'已归档':v.due.includes(w.id)?'待复习':`${w.stage} 阶`}</span></button>)}
 </div>;
}
