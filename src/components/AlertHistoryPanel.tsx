// 2026-12-03：外部任务提醒（AI Agent / CLI）历史回看子页，点掉气泡后仍可溯源与直达 Herdr 分屏。
import type { ExternalAlert } from '../lib/types';
import { clock, dateLabel } from '../lib/format';
import { SubpageHeader } from './SubpageHeader';

const sourceLabels: Record<string, string> = {
  herdr: 'Herdr',
  codex: 'Codex',
  gemini: 'Gemini',
  claude: 'Claude',
  cli: '任务',
};

export function AlertHistoryPanel({ history, today, busy, onBack, onFocus, onClear, onOpenIntegrations }: {
  history: ExternalAlert[];
  today: string;
  busy: boolean;
  onBack: () => void;
  onFocus: (alert: ExternalAlert) => void;
  onClear: () => void;
  onOpenIntegrations: () => void;
}) {
  return (
    <div className="feature-body">
      <SubpageHeader
        title="AI 动态记录"
        onBack={onBack}
        action={history.length > 0 ? (
          <button type="button" className="sp-sec-action" disabled={busy} onClick={onClear}>清空</button>
        ) : (
          <button type="button" className="sp-sec-action" onClick={onOpenIntegrations}>接入设置</button>
        )}
      />
      {!history.length && (
        <div className="empty-state">
          最近还没有收到 AI Agent 通知。
          <small>接入 Claude Code / Codex / Gemini / Herdr 后，完成与审批提醒都会保留在这里。</small>
        </div>
      )}
      <div className="alert-history-list">
        {history.map(item => (
          <article className={`alert-history-item ${item.status}`} key={`${item.id}-${item.createdAt}`}>
            <div className="alert-head">
              <span className={`alert-source ${item.status}`}>{sourceLabels[item.source] ?? item.source}</span>
              <strong className="alert-title">{item.title}</strong>
              <span className="alert-meta">{dateLabel(item.createdAt.slice(0, 10), today)} {clock(item.createdAt)}</span>
            </div>
            {item.body && <p className="alert-body">{item.body}</p>}
            <div className="alert-foot">
              <span className="alert-meta">{item.context || (item.status === 'blocked' ? '等待确认' : '已完成')}</span>
              {item.terminalId && (
                <button type="button" className="text-button" disabled={busy} onClick={() => onFocus(item)}>
                  去看看 →
                </button>
              )}
            </div>
          </article>
        ))}
      </div>
    </div>
  );
}
