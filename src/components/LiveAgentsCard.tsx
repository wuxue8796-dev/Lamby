// 2026-12-15：多 Agent「进行中」极简微看板，展示运行中的 AI 任务来源、项目名、实时已耗时，点击直达对应项目窗口。
import { useEffect, useState } from 'react';
import { alertDuration } from '../lib/format';
import { tr } from '../lib/i18n';
import type { Language, WorkingAgent } from '../lib/types';

export function LiveAgentsCard({
  items,
  lang = 'zh',
  onFocus,
  onClose,
}: {
  items: WorkingAgent[];
  lang?: Language;
  onFocus: (item: WorkingAgent) => void;
  onClose: () => void;
}) {
  const [nowMs, setNowMs] = useState(() => Date.now());
  useEffect(() => {
    const id = setInterval(() => setNowMs(Date.now()), 1000);
    return () => clearInterval(id);
  }, []);

  return (
    <div className="pet-bubble live-agents-card" data-hit-target="box" role="dialog" aria-label={tr(lang, '运行中的 AI 任务', 'Active AI agents')}>
      <div className="live-agents-head">
        <span className="live-agents-title">
          <span className="pet-working-dot" aria-hidden="true" />
          <strong>{tr(lang, `进行中的 AI（${items.length}）`, `Active AI (${items.length})`)}</strong>
        </span>
        <button type="button" className="icon-btn" aria-label={tr(lang, '关闭进行中列表', 'Close active list')} onClick={onClose}>×</button>
      </div>
      <div className="live-agents-list">
        {items.map(item => {
          const elapsedSecs = item.startedAtMs > 0 ? Math.max(1, Math.floor((nowMs - item.startedAtMs) / 1000)) : 0;
          const canJump = Boolean(item.terminalId || item.appName);
          return (
            <button
              key={item.id}
              type="button"
              className={`live-agent-row ${canJump ? 'clickable' : ''}`}
              disabled={!canJump}
              onClick={() => canJump && onFocus(item)}
              title={canJump ? tr(lang, '点击跳转到对应窗口', 'Click to jump to window') : undefined}
            >
              <span className="alert-source done">{item.app}</span>
              <span className="live-agent-info">
                <strong>{item.project}</strong>
                {item.title && item.title !== item.project && <small>{item.title}</small>}
              </span>
              <span className="live-agent-elapsed">
                {elapsedSecs > 0 ? alertDuration(elapsedSecs) : tr(lang, '刚刚', 'now')}
              </span>
            </button>
          );
        })}
      </div>
    </div>
  );
}
