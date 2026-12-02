// 2026-12-01：全局子页面统一返回头，避免子页右上角「×」与关闭主面板冲突。
import type { ReactNode } from 'react';
export function SubpageHeader({ title, onBack, action }: { title: string; onBack: () => void; action?: ReactNode }) {
  return (
    <div className="sp-subhead">
      <button type="button" className="sp-back-btn" onClick={onBack}>
        <span className="sp-back-arrow" aria-hidden="true">←</span>
        <span>{title}</span>
      </button>
      {action}
    </div>
  );
}
