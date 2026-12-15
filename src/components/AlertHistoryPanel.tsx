// 2026-12-03：外部任务提醒（AI Agent / CLI）历史回看子页，支持中英文双语，点掉气泡后仍可溯源与直达 Herdr 分屏。
import type { ExternalAlert, Language } from '../lib/types';
import { alertDuration, clock, dateLabel } from '../lib/format';
import { getSourceLabel, tr } from '../lib/i18n';
import { SubpageHeader } from './SubpageHeader';

export function AlertHistoryPanel({ history, today, lang = 'zh', busy, onBack, onFocus, onClear, onOpenIntegrations }: {
  history: ExternalAlert[];
  today: string;
  lang?: Language;
  busy: boolean;
  onBack: () => void;
  onFocus: (alert: ExternalAlert) => void;
  onClear: () => void;
  onOpenIntegrations: () => void;
}) {
  return (
    <div className="feature-body">
      <SubpageHeader
        title={tr(lang, 'AI 动态记录', 'AI Activity')}
        onBack={onBack}
        action={history.length > 0 ? (
          <button type="button" className="sp-sec-action" disabled={busy} onClick={onClear}>{tr(lang, '清空', 'Clear')}</button>
        ) : (
          <button type="button" className="sp-sec-action" onClick={onOpenIntegrations}>{tr(lang, '接入设置', 'Integrations')}</button>
        )}
      />
      {!history.length && (
        <div className="empty-state">
          {tr(lang, '最近还没有收到 AI Agent 通知。', 'No AI Agent notifications yet.')}
          <small>{tr(lang, '接入 Claude Code / Codex / Gemini / Herdr 后，完成与审批提醒都会保留在这里。', 'Connect Claude Code, Codex, Gemini, or Herdr to see recent alerts here.')}</small>
        </div>
      )}
      <div className="alert-history-list">
        {history.map(item => (
          <article className={`alert-history-item ${item.status}`} key={`${item.id}-${item.createdAt}`}>
            <div className="alert-head">
              <span className={`alert-source ${item.status}`}>{getSourceLabel(lang, item.source)}</span>
              <strong className="alert-title">{item.title}</strong>
              <span className="alert-meta">{dateLabel(item.createdAt.slice(0, 10), today, lang)} {clock(item.createdAt)}</span>
            </div>
            {item.body && <p className="alert-body">{item.body}</p>}
            <div className="alert-foot">
              <span className="alert-meta">
                {[
                  item.context || (item.status === 'blocked' ? tr(lang, '等待确认', 'Needs approval') : tr(lang, '已完成', 'Completed')),
                  item.durationSecs ? `${tr(lang, '耗时 ', '')}${alertDuration(item.durationSecs)}` : '',
                ].filter(Boolean).join(' · ')}
              </span>
              {(item.terminalId || item.appName) && (
                <button type="button" className="text-button" disabled={busy} onClick={() => onFocus(item)}>
                  {tr(lang, '去看看 →', 'Open →')}
                </button>
              )}
            </div>
          </article>
        ))}
      </div>
    </div>
  );
}
