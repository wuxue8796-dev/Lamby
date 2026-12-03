// 2026-12-03：英文词库与间隔复习接入中英文双语，保留翻卡键盘快捷键（Space 揭晓 / 1-3 评分 / R 朗读）。
// 2026-12-01：按原型方案一重构英文页，提醒设置与复习记录归位到复习卡，低频项收纳至更多菜单。
import { useCallback, useEffect, useRef, useState } from 'react';
import type { Language, Snapshot, Send, Word, WordDraft } from '../lib/types';
import { speak } from '../lib/api';
import { SubpageHeader } from './SubpageHeader';
import { TimePicker } from './TimePicker';
import { clock, dateLabel } from '../lib/format';
import { tr } from '../lib/i18n';

function WordEditor({ word, lang, send, onClose }: { word?: Word; lang: Language; send: Send; onClose: () => void }) {
  const [draft, setDraft] = useState<WordDraft>(word?.draft ?? { text: '', meaning: '', example: '', tag: '' });
  const [saving, setSaving] = useState(false);
  function patch(d: Partial<WordDraft>) { setDraft(v => ({ ...v, ...d })); }
  return <form className="task-editor" onSubmit={async e => { e.preventDefault(); if (saving) return; setSaving(true); if (await send({ op: 'save_word', id: word?.id ?? null, draft })) onClose(); setSaving(false); }}>
    <SubpageHeader title={word ? tr(lang, '编辑词条', 'Edit Word') : tr(lang, '收录一句英文', 'Add Word')} onBack={onClose} action={word ? <button type="button" className="sp-sec-action" disabled={saving} onClick={async () => { if (await send({ op: 'archive_word', id: word.id, archived: !word.archived })) onClose(); }}>{word.archived ? tr(lang, '恢复', 'Restore') : tr(lang, '归档', 'Archive')}</button> : undefined} />
    <div className="sp-form">
      <label className="sp-field-row"><span>{tr(lang, '单词或短语', 'Word / Phrase')}</span><input className="sp-input" aria-label={tr(lang, '英文', 'Word')} placeholder="e.g. serendipity" autoFocus required maxLength={200} value={draft.text} onChange={e => patch({ text: e.target.value })} /></label>
      <textarea className="sp-textarea" required aria-label={tr(lang, '中文释义', 'Meaning')} placeholder={tr(lang, '用自己的话记下意思', 'Write the meaning in your own words')} rows={2} maxLength={2000} value={draft.meaning} onChange={e => patch({ meaning: e.target.value })} />
      <textarea className="sp-textarea" aria-label={tr(lang, '英文例句', 'Example')} placeholder={tr(lang, '例句（可选）', 'Example sentence (optional)')} rows={2} maxLength={3000} value={draft.example} onChange={e => patch({ example: e.target.value })} />
      <label className="sp-field-row"><span>{tr(lang, '标签', 'Tag')}</span><input className="sp-input" aria-label={tr(lang, '词条标签', 'Tag')} placeholder={tr(lang, '例如：小说 / 日常', 'e.g. reading / daily')} maxLength={100} value={draft.tag} onChange={e => patch({ tag: e.target.value })} /></label>
      <div className="sp-actions"><button className="btn-sage sp-submit-btn" type="submit" disabled={saving || !draft.text.trim() || !draft.meaning.trim()}>{tr(lang, '保存词条', 'Save')}</button></div>
    </div>
  </form>;
}

export function VocabularyPanel({ snapshot: s, send, busy, onError }: { snapshot: Snapshot; send: Send; busy: boolean; onError: (e: string) => void }) {
  const v = s.vocabulary;
  const lang: Language = s.settings.language ?? 'zh';
  const [editing, setEditing] = useState<Word | 'new' | null>(null);
  const [mode, setMode] = useState<'library' | 'review' | 'import' | 'settings' | 'history'>('library');
  const [search, setSearch] = useState('');
  const [archived, setArchived] = useState(false);
  const [text, setText] = useState('');
  const [queue, setQueue] = useState<string[]>([]);
  const [revealed, setRevealed] = useState(false);
  const [prefs, setPrefs] = useState(v.preferences);
  const [working, setWorking] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);
  const moreBtnRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!menuOpen) return;
    const outside = (event: PointerEvent) => { if (!menuRef.current?.contains(event.target as Node)) setMenuOpen(false); };
    document.addEventListener('pointerdown', outside);
    return () => document.removeEventListener('pointerdown', outside);
  }, [menuOpen]);

  const say = useCallback(async (value: string) => { try { await speak(value); } catch (e) { onError(String(e)); } }, [onError]);
  const gradeCurrentWord = useCallback(async (wordId: string, grade: 'forget' | 'fuzzy' | 'remember') => {
    if (busy || working) return;
    setWorking(true);
    if (await send({ op: 'review_word', id: wordId, grade })) { setQueue(q => q.slice(1)); setRevealed(false); }
    setWorking(false);
  }, [busy, send, working]);
  const currentReviewWord = mode === 'review' ? v.words.find(w => w.id === queue[0]) : undefined;

  useEffect(() => {
    if (mode !== 'review' || !currentReviewWord) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA')) return;
      if (e.key === 'r' || e.key === 'R') { e.preventDefault(); void say(currentReviewWord.draft.text); return; }
      if (!revealed && (e.code === 'Space' || e.key === ' ' || e.key === 'Enter')) { e.preventDefault(); setRevealed(true); return; }
      if (revealed) {
        if (e.key === '1') { e.preventDefault(); void gradeCurrentWord(currentReviewWord.id, 'forget'); }
        else if (e.key === '2') { e.preventDefault(); void gradeCurrentWord(currentReviewWord.id, 'fuzzy'); }
        else if (e.key === '3') { e.preventDefault(); void gradeCurrentWord(currentReviewWord.id, 'remember'); }
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [mode, currentReviewWord, revealed, gradeCurrentWord, say]);

  function review() { setMenuOpen(false); setQueue(v.due.slice(0, v.preferences.batchSize)); setRevealed(false); setMode('review'); }
  if (editing) return <WordEditor key={editing === 'new' ? 'new' : editing.id} word={editing === 'new' ? undefined : editing} lang={lang} send={send} onClose={() => setEditing(null)} />;
  if (mode === 'review') {
    const word = currentReviewWord;
    return <div className="feature-body"><SubpageHeader title={tr(lang, '复习词条', 'Review Cards')} onBack={() => setMode('library')} />{word ? <div className="flashcard"><div className="eyebrow">{tr(lang, `还剩 ${queue.length} 个`, `${queue.length} left`)}</div><h2>{word.draft.text}</h2><button className="pronounce" aria-label={tr(lang, '朗读英文', 'Pronounce')} onClick={() => void say(word.draft.text)}>♬ {tr(lang, '听发音', 'Pronounce')}</button>{revealed ? <><p className="word-meaning">{word.draft.meaning}</p>{word.draft.example && <p className="word-example">{word.draft.example}</p>}<div className="grade-buttons">{([['forget', tr(lang, '忘记', 'Again'), tr(lang, '10 分钟后', '10m')], ['fuzzy', tr(lang, '模糊', 'Hard'), tr(lang, '1 小时后', '1h')], ['remember', tr(lang, '记住', 'Good'), tr(lang, '延长间隔', 'Next step')]] as const).map(([grade, label, hint]) => <button aria-label={label} className={grade === 'remember' ? 'btn-sage' : 'btn-ghost'} key={grade} disabled={busy || working} onClick={() => void gradeCurrentWord(word.id, grade)}>{label}<small>{hint}</small></button>)}</div><p className="kbd-hint">{tr(lang, '快捷键：1 忘记 · 2 模糊 · 3 记住 · R 朗读', 'Keys: 1 Again · 2 Hard · 3 Good · R Speak')}</p></> : <><button className="btn-sage reveal-button" onClick={() => setRevealed(true)}>{tr(lang, '查看释义', 'Show answer')}</button><p className="kbd-hint">{tr(lang, '快捷键：Space 查看释义 · R 朗读', 'Keys: Space Reveal · R Speak')}</p></>}</div> : <div className="empty-state">{tr(lang, '这一组复习完成啦', 'Session complete!')}<button className="btn-ghost" onClick={() => setMode('library')}>{tr(lang, '回到词库', 'Back to list')}</button></div>}</div>;
  }
  if (mode === 'import') return <form className="task-editor" onSubmit={async e => { e.preventDefault(); setWorking(true); if (await send({ op: 'import_words', text })) { setText(''); setMode('library'); } setWorking(false); }}><SubpageHeader title={tr(lang, '批量收录', 'Batch Import')} onBack={() => setMode('library')} /><div className="sp-form"><textarea className="sp-textarea" aria-label={tr(lang, '批量英文词条', 'Batch words')} placeholder={tr(lang, '英文\t释义\t例句（可选）\t标签（可选）\nhabit\t习惯\nkeep going\t坚持下去', 'Word\tMeaning\tExample (opt)\tTag (opt)\nhabit\tA regular practice')} rows={6} required value={text} onChange={e => setText(e.target.value)} /><div className="sp-actions"><button className="btn-sage sp-submit-btn" disabled={working || !text.trim()} type="submit">{tr(lang, '收录词条', 'Import')}</button></div></div></form>;
  if (mode === 'settings') return <form className="task-editor" onSubmit={async e => { e.preventDefault(); setWorking(true); if (await send({ op: 'save_review_preferences', preferences: prefs })) setMode('library'); setWorking(false); }}><SubpageHeader title={tr(lang, '复习提醒设置', 'Review Reminders')} onBack={() => setMode('library')} /><div className="sp-form"><label className="sp-check-label"><input type="checkbox" checked={prefs.enabled} onChange={e => setPrefs(p => ({ ...p, enabled: e.target.checked }))} />{tr(lang, '开启复习提醒', 'Enable review reminders')}</label><label className="sp-field-row"><span>{tr(lang, '间隔分钟', 'Interval (min)')}</span><input className="sp-input" required type="number" min={10} max={1440} value={prefs.intervalMinutes} onChange={e => setPrefs(p => ({ ...p, intervalMinutes: e.target.valueAsNumber }))} /></label><TimePicker label={tr(lang, '复习开始', 'Start')} value={prefs.start} onChange={start => setPrefs(p => ({ ...p, start }))} /><TimePicker label={tr(lang, '复习结束', 'End')} value={prefs.end} onChange={end => setPrefs(p => ({ ...p, end }))} /><label className="sp-field-row"><span>{tr(lang, '每天最多提醒', 'Max daily')}</span><input className="sp-input" required type="number" min={1} max={20} value={prefs.dailyLimit} onChange={e => setPrefs(p => ({ ...p, dailyLimit: e.target.valueAsNumber }))} /></label><label className="sp-field-row"><span>{tr(lang, '每组词数', 'Batch size')}</span><input className="sp-input" required type="number" min={1} max={10} value={prefs.batchSize} onChange={e => setPrefs(p => ({ ...p, batchSize: e.target.valueAsNumber }))} /></label><div className="sp-actions"><button className="btn-sage sp-submit-btn" disabled={working} type="submit">{tr(lang, '保存设置', 'Save')}</button></div></div></form>;
  if (mode === 'history') return <div className="feature-body"><SubpageHeader title={tr(lang, '复习记录', 'Review History')} onBack={() => setMode('library')} />{!v.history.length && <div className="empty-state">{tr(lang, '暂无复习记录', 'No review history yet.')}</div>}{[...v.history].sort((a, b) => b.at.localeCompare(a.at)).map(r => <div className="day-record" key={r.id}><span><strong>{v.words.find(w => w.id === r.wordId)?.draft.text ?? r.wordId}</strong><small>{dateLabel(r.at.slice(0, 10), s.today, lang)} {clock(r.at)}</small></span><span className={`status-badge ${r.grade === 'remember' ? 'completed' : r.grade === 'fuzzy' ? 'fuzzy' : ''}`}>{{ forget: tr(lang, '忘记', 'Again'), fuzzy: tr(lang, '模糊', 'Hard'), remember: tr(lang, '记住', 'Good') }[r.grade]}</span></div>)}</div>;

  const words = v.words.filter(w => w.archived === archived && `${w.draft.text} ${w.draft.meaning} ${w.draft.tag}`.toLowerCase().includes(search.toLowerCase()));
  return <div className="feature-body">
    <div className="vocab-summary">
      <button type="button" className="vocab-bell-btn" aria-label={tr(lang, '复习提醒设置', 'Review reminders')} title={tr(lang, '复习提醒设置', 'Review reminders')} onClick={() => { setMenuOpen(false); setPrefs(v.preferences); setMode('settings'); }}>🔔</button>
      <div className="vocab-summary-top">
        <strong className="vocab-review-num">{v.due.length}</strong>
        <span className="vocab-review-sub">{tr(lang, '待复习 ·', 'due ·')}</span>
        <button type="button" className="vocab-review-link" onClick={() => { setMenuOpen(false); setMode('history'); }}>{tr(lang, `今日已复习 ${v.reviewedToday} ›`, `${v.reviewedToday} reviewed today ›`)}</button>
      </div>
      <button type="button" className="btn-sage vocab-start-btn" disabled={!v.due.length} onClick={review}>{tr(lang, '开始复习', 'Start Review')}</button>
    </div>
    <div className="vocab-sec-head">
      {archived ? <span className="vocab-sec-title-group"><span className="vocab-sec-title">{tr(lang, '已归档', 'Archived')}</span><button type="button" className="text-button" onClick={() => setArchived(false)}>{tr(lang, '返回在学', 'Active list')}</button></span> : <span className="vocab-sec-title">{tr(lang, '我的英文', 'Vocabulary')}</span>}
      <div ref={menuRef} className="vocab-head-actions" onKeyDown={event => { if (event.key === 'Escape' && menuOpen) { event.preventDefault(); event.stopPropagation(); setMenuOpen(false); moreBtnRef.current?.focus(); } }}>
        <button type="button" className="vocab-add-btn" onClick={() => { setMenuOpen(false); setEditing('new'); }}>{tr(lang, '＋ 收录', '+ Add')}</button>
        <button ref={moreBtnRef} type="button" className="vocab-more-btn" aria-label={tr(lang, '更多操作', 'More actions')} title={tr(lang, '更多操作', 'More actions')} aria-haspopup="menu" aria-expanded={menuOpen} onClick={() => setMenuOpen(o => !o)}>⋯</button>
        {menuOpen && <div className="vocab-dropdown" role="menu" aria-label={tr(lang, '词库更多操作', 'Vocabulary menu')}>
          <button type="button" role="menuitem" className="vocab-drop-item" onClick={() => { setMenuOpen(false); setMode('import'); }}>📥 {tr(lang, '批量收录', 'Batch import')}</button>
          <button type="button" role="menuitem" className="vocab-drop-item" onClick={() => { setMenuOpen(false); setMode('history'); }}>🕒 {tr(lang, '复习记录', 'History')}</button>
          <button type="button" role="menuitem" className="vocab-drop-item" onClick={() => { setMenuOpen(false); setArchived(a => !a); }}>{archived ? `📚 ${tr(lang, '返回在学', 'Active')}` : `📦 ${tr(lang, '已归档', 'Archived')}`}</button>
          <button type="button" role="menuitem" className="vocab-drop-item" onClick={() => { setMenuOpen(false); setPrefs(v.preferences); setMode('settings'); }}>🔔 {tr(lang, '提醒设置', 'Reminders')}</button>
        </div>}
      </div>
    </div>
    <div className="vocab-search"><span className="vocab-search-icon" aria-hidden="true">🔍</span><input aria-label={tr(lang, '搜索英文词库', 'Search vocabulary')} placeholder={tr(lang, '搜索英文、释义或标签', 'Search word, meaning, or tag')} value={search} onChange={e => setSearch(e.target.value)} /></div>
    {!words.length && <div className="empty-state vocab-empty">{search ? tr(lang, '还没有找到这个词', 'No matching words') : archived ? tr(lang, '还没有已归档的英文', 'No archived words') : tr(lang, '把遇见的英文，放在这里', 'Save words you encounter here.')}</div>}
    {words.map(w => <button type="button" className="word-row" key={w.id} onClick={() => setEditing(w)} title={`${w.draft.text} · ${w.draft.meaning}`}><span><strong>{w.draft.text}</strong><small>{w.draft.meaning}</small></span><span className="status-badge">{w.archived ? tr(lang, '已归档', 'Archived') : v.due.includes(w.id) ? tr(lang, '待复习', 'Due') : tr(lang, `${w.stage} 阶`, `Lv.${w.stage}`)}</span></button>)}
  </div>;
}
