// 2026-12-14：从 SettingsPanel 拆出「模块与数据」分组 Tab，新增默认折叠的本机状态诊断只读面板。
import { useState } from 'react';
import type { DiagnosticsSnapshot, Language, Send, Settings, Snapshot } from '../../lib/types';
import { backup, getDiagnostics } from '../../lib/api';
import { tr } from '../../lib/i18n';

export function ModulesTab({
  snapshot: s,
  draft,
  lang,
  working,
  setWorking,
  send,
  onSnapshot,
  onNotice,
  onError,
  patchInstant,
}: {
  snapshot: Snapshot;
  draft: Settings;
  lang: Language;
  working: boolean;
  setWorking: (v: boolean) => void;
  send: Send;
  onSnapshot: (s: Snapshot) => void;
  onNotice: (msg: string) => void;
  onError: (msg: string) => void;
  patchInstant: (part: Partial<Settings>, message?: string) => void;
}) {
  const [diag, setDiag] = useState<DiagnosticsSnapshot | null>(null);
  const [diagLoaded, setDiagLoaded] = useState(false);

  async function refreshDiag() {
    try {
      const next = await getDiagnostics();
      setDiag(next);
      setDiagLoaded(true);
    } catch (e) {
      onError(String(e));
    }
  }

  return (
    <div role="tabpanel" aria-label={tr(lang, '模块与数据设置', 'Modules & Data settings')}>
      <div className="settings-section first">
        <div className="section-title">{tr(lang, '自用扩展模块 · 按需显隐', 'Optional Modules')}</div>
        <label className="check-label">
          <input
            type="checkbox"
            checked={draft.showRoutines}
            onChange={e => patchInstant({ showRoutines: e.target.checked }, tr(lang, '导航模块已更新。', 'Modules updated.'))}
          />
          {tr(lang, '显示「固定计划」习惯打卡', 'Show Weekly Routines')}
        </label>
        <label className="check-label">
          <input
            type="checkbox"
            checked={draft.showVocabulary}
            onChange={e => patchInstant({ showVocabulary: e.target.checked }, tr(lang, '导航模块已更新。', 'Modules updated.'))}
          />
          {tr(lang, '显示「英文」词库与间隔复习', 'Show English Vocabulary')}
        </label>
        <label className="check-label">
          <input
            type="checkbox"
            checked={draft.showAnniversaries}
            onChange={e => patchInstant({ showAnniversaries: e.target.checked }, tr(lang, '导航模块已更新。', 'Modules updated.'))}
          />
          {tr(lang, '显示「节日与纪念」阴历/阳历提醒', 'Show Celebrations & Anniversaries')}
        </label>
        <p className="helper">{tr(lang, '关闭仅隐藏入口保持首屏极简，已有计划、词条和纪念日数据会完整保留在本地 SQLite 中，随时可重新开启。', 'Hiding only removes navigation tabs for a cleaner view. All local SQLite records remain safely stored.')}</p>
      </div>

      <div className="settings-section">
        <div className="section-title">{tr(lang, '本地数据与引导', 'Local Backup & Onboarding')}</div>
        <div className="backup-actions">
          {(['export', 'import'] as const).map(kind => (
            <button
              className="btn-ghost"
              key={kind}
              disabled={working}
              onClick={async () => {
                setWorking(true);
                onNotice('');
                try {
                  const data = await backup(kind);
                  if (data) onSnapshot(data);
                  onNotice(
                    kind === 'export'
                      ? tr(lang, '备份操作已结束。', 'Backup export finished.')
                      : data
                        ? tr(lang, '备份已合并。', 'Backup merged.')
                        : tr(lang, '已取消导入。', 'Import cancelled.'),
                  );
                } catch (e) {
                  onError(String(e));
                } finally {
                  setWorking(false);
                }
              }}
            >
              {kind === 'export' ? tr(lang, '导出备份', 'Export JSON') : tr(lang, '导入合并', 'Import & Merge')}
            </button>
          ))}
          <button
            type="button"
            className="text-button"
            disabled={working}
            onClick={() => patchInstant({ onboardingDone: false }, tr(lang, '已重新开启欢迎引导。', 'Welcome guide re-enabled.'))}
          >
            {tr(lang, '重看引导', 'Replay guide')}
          </button>
        </div>
      </div>

      {s.archivedTasks.length > 0 && (
        <details className="settings-section">
          <summary>{tr(lang, `已归档任务（${s.archivedTasks.length}）`, `Archived tasks (${s.archivedTasks.length})`)}</summary>
          <div className="archive-list">
            {s.archivedTasks.map(task => (
              <div className="archive-item" key={task.id}>
                <span>{task.title}</span>
                <button type="button" className="btn-ghost" onClick={() => void send({ op: 'restore_task', id: task.id })}>{tr(lang, '恢复', 'Restore')}</button>
              </div>
            ))}
          </div>
        </details>
      )}

      <details
        className="settings-section"
        onToggle={e => {
          if ((e.currentTarget as HTMLDetailsElement).open) {
            void refreshDiag();
          }
        }}
      >
        <summary>{tr(lang, '本机状态诊断（只读）', 'Local Diagnostics (Read-only)')}</summary>
        <div className="diag-box">
          <div className="diag-head">
            <span className="helper">{tr(lang, '实时查看无感传感、免打扰判定与点击穿透状态', 'Live sensor, DND reason & click-through state')}</span>
            <button type="button" className="text-button" onClick={() => void refreshDiag()}>{tr(lang, '刷新', 'Refresh')}</button>
          </div>
          {diag ? (
            <dl className="diag-grid">
              <div><dt>{tr(lang, '系统空闲', 'OS Idle')}</dt><dd>{diag.idleSeconds}s</dd></div>
              <div><dt>{tr(lang, '锁屏态', 'Locked')}</dt><dd>{diag.screenLocked ? 'true' : 'false'}</dd></div>
              <div><dt>{tr(lang, '防息屏', 'Keep Awake')}</dt><dd>{diag.displaySleepPrevented ? 'true' : 'false'}</dd></div>
              <div><dt>{tr(lang, '自动免打扰', 'Auto-DND')}</dt><dd>{diag.autoDndReason ?? 'off'}</dd></div>
              <div><dt>{tr(lang, '前台应用', 'Front App')}</dt><dd>{diag.frontmostApp ?? '—'}</dd></div>
              <div><dt>{tr(lang, '贴边吸附', 'Dock Edge')}</dt><dd>{diag.dockEdge ?? 'none'}</dd></div>
              <div><dt>{tr(lang, '离开/瞌睡', 'Away/Sleepy')}</dt><dd>{`${diag.awayActive ? 'away' : 'active'} / ${diag.systemSleepy ? 'sleepy' : 'awake'}`}</dd></div>
              <div><dt>{tr(lang, 'Herdr 轮询', 'Herdr Poll')}</dt><dd>{diag.herdrPollSecs ? `${diag.herdrPollSecs}s` : '—'}</dd></div>
              <div><dt>{tr(lang, '活跃 Agent', 'Agents')}</dt><dd>{diag.workingCount}</dd></div>
              <div><dt>{tr(lang, '点击穿透', 'Pass-through')}</dt><dd>{`${diag.clickThroughActive ? 'on' : 'off'} (${diag.hitRegionsCount})`}</dd></div>
            </dl>
          ) : (
            <p className="helper">{diagLoaded ? tr(lang, '当前为浏览器预览模式，桌面端可用实时诊断。', 'Live diagnostics are available in the desktop app.') : tr(lang, '正在读取本机状态…', 'Reading local state…')}</p>
          )}
        </div>
      </details>
    </div>
  );
}
