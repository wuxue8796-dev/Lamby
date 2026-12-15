// 2026-12-14：从 SettingsPanel 拆出「专注与健康」分组 Tab，新增可选 20-20-20 护眼微提醒配置。
import { useState } from 'react';
import type { AmbientSound, DndMode, Language, Send, Settings, Snapshot } from '../../lib/types';
import { previewBreakOverlay } from '../../lib/api';
import { clock } from '../../lib/format';
import { tr } from '../../lib/i18n';
import { playChime, previewAmbientSound } from '../../lib/sound';
import { TimePicker } from '../TimePicker';

export function FocusTab({
  snapshot: s,
  draft,
  lang,
  dirty,
  working,
  send,
  onSelectDnd,
  onNotice,
  onError,
  patchInstant,
  patchDraft,
  flushDraft,
}: {
  snapshot: Snapshot;
  draft: Settings;
  lang: Language;
  dirty: boolean;
  working: boolean;
  send: Send;
  onSelectDnd: (mode: DndMode) => Promise<void>;
  onNotice: (msg: string) => void;
  onError: (msg: string) => void;
  patchInstant: (part: Partial<Settings>, message?: string) => void;
  patchDraft: (part: Partial<Settings>) => void;
  flushDraft: () => Promise<void>;
}) {
  const [quietAppInput, setQuietAppInput] = useState('');
  const quietApps = draft.quietApps ?? [];
  const addQuietApp = (raw: string) => {
    const trimmed = raw.trim();
    if (!trimmed) return;
    if (quietApps.some(a => a.toLowerCase() === trimmed.toLowerCase())) {
      setQuietAppInput('');
      return;
    }
    patchInstant({ quietApps: [...quietApps, trimmed].slice(0, 30) }, tr(lang, `已添加静默应用：${trimmed}`, `Added quiet app: ${trimmed}`));
    setQuietAppInput('');
  };
  const removeQuietApp = (target: string) => {
    patchInstant({ quietApps: quietApps.filter(a => a !== target) }, tr(lang, `已移除：${target}`, `Removed: ${target}`));
  };

  return (
    <form role="tabpanel" aria-label={tr(lang, '专注与健康设置', 'Focus & Health settings')} onSubmit={e => { e.preventDefault(); void flushDraft(); }}>
      <div className="settings-section first">
        <div className="section-title">
          <span>{tr(lang, '会议 / 投屏免打扰', 'Meeting / Screen-Share DND')}</span>
          {s.dndActive && (
            <span className="status-badge blocked">
              {s.autoDndActive && s.settings.dndMode === 'off'
                ? (s.autoDndReason === 'mic'
                  ? tr(lang, '自动免打扰 · 会议中', 'Auto-DND · Mic')
                  : s.autoDndReason?.startsWith('app:')
                    ? tr(lang, `自动免打扰 · ${s.autoDndReason.slice(4)}`, `Auto-DND · ${s.autoDndReason.slice(4)}`)
                    : tr(lang, '自动免打扰 · 演示中', 'Auto-DND · Presenting'))
                : tr(lang, '免打扰中', 'Muted')}
            </span>
          )}
        </div>
        <div className="dnd-pills" role="group" aria-label={tr(lang, '免打扰模式', 'DND mode')}>
          {([
            ['off', tr(lang, '关闭', 'Off')],
            ['1h', tr(lang, '静音 1 小时', 'Mute 1h')],
            ['indefinite', tr(lang, '直到手动关闭', 'Until off')],
          ] as const).map(([mode, label]) => (
            <button
              key={mode}
              type="button"
              className={s.settings.dndMode === mode ? 'active' : ''}
              aria-pressed={s.settings.dndMode === mode}
              disabled={working}
              onClick={() => void onSelectDnd(mode)}
            >
              {label}
            </button>
          ))}
        </div>
        <label className="check-label">
          <input
            type="checkbox"
            checked={draft.autoMeetingDnd}
            onChange={e => patchInstant({ autoMeetingDnd: e.target.checked })}
          />
          {tr(lang, '开会 / 投屏自动免打扰（零录音权限）', 'Auto-mute during meetings & presentations (no mic permission)')}
        </label>
        <p className="helper">
          {s.autoDndActive && s.settings.dndMode === 'off'
            ? (s.autoDndReason === 'mic'
              ? tr(lang, '已检测到麦克风正在通话或开会，自动暂缓喝水弹窗、提示音与强制遮罩，结束后自动恢复。', 'Microphone activity detected — reminders, chimes, and break overlays are paused automatically.')
              : s.autoDndReason?.startsWith('app:')
                ? tr(lang, `当前前台应用「${s.autoDndReason.slice(4)}」在静默名单中，已自动暂缓提醒与遮罩。`, `"${s.autoDndReason.slice(4)}" is in your quiet apps list — alerts are muted while active.`)
                : tr(lang, '已检测到全屏演示或投屏状态，自动暂缓提醒与强制遮罩，结束后自动恢复。', 'Presentation mode detected — reminders and break overlays are paused automatically.'))
            : s.dndActive
              ? s.settings.dndMode === '1h' && s.settings.dndUntil
                ? tr(lang, `免打扰生效至 ${clock(s.settings.dndUntil)}，期间暂停喝水弹窗、提示音与系统横幅。`, `Muted until ${clock(s.settings.dndUntil)} — hydration popups, chimes, and OS banners are paused.`)
                : tr(lang, '持续免打扰中，期间暂停喝水弹窗、提示音与系统横幅。', 'Muted indefinitely — hydration popups, chimes, and OS banners are paused.')
              : tr(lang, '开会、录屏或演示时自动静默非紧急提醒，也可随时手动开启 1 小时静音。', 'Automatically mutes reminders during meetings or presentations, or mute manually anytime.')}
        </p>
        <div className="quiet-apps-block">
          <span className="quiet-apps-label">{tr(lang, '前台应用自动静默名单（零权限）', 'Quiet apps list (auto-mute when frontmost)')}</span>
          <div className="quiet-apps-input-row">
            <input
              type="text"
              placeholder={tr(lang, '输入应用名，如 OBS / Keynote', 'App name, e.g. OBS / Keynote')}
              value={quietAppInput}
              onChange={e => setQuietAppInput(e.target.value)}
              onKeyDown={e => {
                if (e.key === 'Enter') {
                  e.preventDefault();
                  addQuietApp(quietAppInput);
                }
              }}
            />
            <button type="button" className="btn-ghost" disabled={!quietAppInput.trim()} onClick={() => addQuietApp(quietAppInput)}>
              {tr(lang, '添加', 'Add')}
            </button>
          </div>
          <div className="quiet-apps-chips">
            {quietApps.map(app => (
              <span key={app} className="quiet-app-tag">
                {app}
                <button type="button" aria-label={tr(lang, `移除 ${app}`, `Remove ${app}`)} onClick={() => removeQuietApp(app)}>×</button>
              </span>
            ))}
            {(['Zoom', 'OBS', 'Keynote', 'Steam'] as const)
              .filter(preset => !quietApps.some(a => a.toLowerCase() === preset.toLowerCase()))
              .map(preset => (
                <button key={preset} type="button" className="quiet-app-preset" onClick={() => addQuietApp(preset)}>
                  + {preset}
                </button>
              ))}
          </div>
        </div>
      </div>

      <div className="settings-section">
        <div className="section-title">{tr(lang, '专注与休息保护', 'Focus & Break Protection')}</div>
        <label>
          {tr(lang, '专注时长（分钟）', 'Focus length (min)')}
          <input
            required
            type="number"
            min={1}
            max={240}
            value={draft.focusMinutes}
            onChange={e => patchDraft({ focusMinutes: e.target.valueAsNumber })}
            onBlur={() => void flushDraft()}
          />
        </label>
        <label>
          {tr(lang, '休息时长（分钟）', 'Break length (min)')}
          <input
            required
            type="number"
            min={1}
            max={120}
            value={draft.breakMinutes}
            onChange={e => patchDraft({ breakMinutes: e.target.valueAsNumber })}
            onBlur={() => void flushDraft()}
          />
        </label>
        <label>
          {tr(lang, '专注结束时', 'When focus ends')}
          <select
            value={draft.focusEndAction}
            onChange={e => patchInstant({ focusEndAction: e.target.value as Settings['focusEndAction'] })}
          >
            <option value="none">{tr(lang, '仅提醒', 'Reminder only')}</option>
            <option value="overlay">{tr(lang, '全屏休息遮罩', 'Full-screen break overlay')}</option>
            <option value="lock_screen">{tr(lang, '强制系统锁屏', 'Lock system screen')}</option>
          </select>
        </label>
        {draft.focusEndAction !== 'none' && (
          <p className="helper">
            {draft.focusEndAction === 'overlay'
              ? tr(lang, '专注结束后将先倒数 10 秒（可延后 5 分钟），随后全屏柔光遮罩进入休息倒计时，紧急情况可长按 3 秒退出。', 'Starts a 10s countdown (snooze 5m), then opens a full-screen soft break overlay (hold 3s to exit early).')
              : tr(lang, '专注结束后将先倒数 10 秒（可延后 5 分钟），随后自动锁定电脑屏幕，支持 macOS 与 Windows。', 'Starts a 10s countdown (snooze 5m), then locks your screen on macOS or Windows.')}
          </p>
        )}
        {draft.focusEndAction === 'overlay' && (
          <button
            type="button"
            className="btn-ghost"
            onClick={() => { onNotice(''); void previewBreakOverlay().catch(e => onError(String(e))); }}
          >
            {tr(lang, '预览遮罩', 'Preview overlay')}
          </button>
        )}
        <div className="sound-row">
          <label className="check-label">
            <input
              type="checkbox"
              checked={draft.soundEnabled}
              onChange={e => {
                const enabled = e.target.checked;
                if (enabled) playChime('done');
                patchInstant({ soundEnabled: enabled }, enabled ? tr(lang, '已开启轻柔提示音。', 'Gentle chimes enabled.') : tr(lang, '已关闭提示音。', 'Chimes muted.'));
              }}
            />
            {tr(lang, '轻柔提示音（专注结束 / AI 冒泡）', 'Gentle chimes (focus / AI alerts)')}
          </label>
          <button type="button" className="text-button" onClick={() => playChime('done')}>{tr(lang, '试听', 'Test')}</button>
        </div>

        <div className="ambient-block">
          <div className="ambient-head">
            <span>{tr(lang, '专注白噪音（零体积离线合成）', 'Focus Ambient Sound (Offline)')}</span>
            {draft.ambientSound !== 'off' && (
              <button
                type="button"
                className="text-button"
                onClick={() => previewAmbientSound(draft.ambientSound, draft.ambientVolume)}
              >
                {tr(lang, '试听', 'Preview')}
              </button>
            )}
          </div>
          <div className="ambient-pills" role="group" aria-label={tr(lang, '专注白噪音类型', 'Ambient sound type')}>
            {([
              ['off', tr(lang, '关闭', 'Off')],
              ['rain', tr(lang, '细雨', 'Rain')],
              ['brown', tr(lang, '暖棕噪', 'Brown')],
              ['fireplace', tr(lang, '暖炉', 'Hearth')],
            ] as readonly [AmbientSound, string][]).map(([kind, label]) => (
              <button
                key={kind}
                type="button"
                className={draft.ambientSound === kind ? 'active' : ''}
                aria-pressed={draft.ambientSound === kind}
                onClick={() => {
                  if (kind !== 'off') previewAmbientSound(kind, draft.ambientVolume);
                  patchInstant({ ambientSound: kind });
                }}
              >
                {label}
              </button>
            ))}
          </div>
          {draft.ambientSound !== 'off' && (
            <>
              <label className="volume-row">
                <span>{tr(lang, `音量（${draft.ambientVolume}%）`, `Volume (${draft.ambientVolume}%)`)}</span>
                <input
                  type="range"
                  aria-label={tr(lang, '白噪音音量', 'Ambient volume')}
                  min={5}
                  max={100}
                  step={5}
                  value={draft.ambientVolume}
                  onChange={e => patchDraft({ ambientVolume: Number(e.target.value) })}
                  onMouseUp={() => void flushDraft()}
                  onKeyUp={() => void flushDraft()}
                  onBlur={() => void flushDraft()}
                />
              </label>
              <label className="check-label">
                <input
                  type="checkbox"
                  checked={draft.ambientOnlyDuringFocus}
                  onChange={e => patchInstant({ ambientOnlyDuringFocus: e.target.checked })}
                />
                {tr(lang, '仅在专注进行时播放（免打扰自动静音）', 'Play only while focusing (auto-mutes in DND)')}
              </label>
            </>
          )}
        </div>
      </div>

      <div className="settings-section">
        <div className="section-title">{tr(lang, '离开工位无感检测', 'Away Detection')}</div>
        <label className="check-label">
          <input
            type="checkbox"
            checked={draft.idleResetEnabled}
            onChange={e => patchInstant({ idleResetEnabled: e.target.checked })}
          />
          {tr(lang, '离开电脑归来后自动顺延喝水提醒', 'Auto-defer hydration after stepping away')}
        </label>
        <label>
          {tr(lang, '离开判定（分钟）', 'Away threshold (min)')}
          <input
            required
            type="number"
            min={1}
            max={60}
            value={draft.idleResetMinutes}
            onChange={e => patchDraft({ idleResetMinutes: e.target.valueAsNumber })}
            onBlur={() => void flushDraft()}
          />
        </label>
        <label className="check-label">
          <input
            type="checkbox"
            checked={draft.pauseFocusOnAway}
            onChange={e => patchInstant({ pauseFocusOnAway: e.target.checked })}
          />
          {tr(lang, '离开工位时自动暂停专注计时', 'Auto-pause focus timer when away')}
        </label>
        <p className="helper">
          {tr(
            lang,
            '仅读取系统空闲秒数与锁屏态（无需输入监控或摄像头权限），看视频或演示时不会误判为离开。',
            'Uses OS idle time & lock state only (no camera or input monitoring permission); skips detection during videos or presentations.',
          )}
        </p>
      </div>

      <div className="settings-section">
        <div className="section-title">{tr(lang, '喝水与 20-20-20 护眼', 'Hydration & 20-20-20 Eye Care')}</div>
        <label className="check-label">
          <input
            type="checkbox"
            checked={draft.hydrationEnabled}
            onChange={e => patchInstant({ hydrationEnabled: e.target.checked })}
          />
          {tr(lang, '开启喝水提醒', 'Enable hydration reminders')}
        </label>
        <label>
          {tr(lang, '间隔（分钟）', 'Interval (min)')}
          <input
            required
            type="number"
            min={1}
            max={1440}
            value={draft.hydrationIntervalMinutes}
            onChange={e => patchDraft({ hydrationIntervalMinutes: e.target.valueAsNumber })}
            onBlur={() => void flushDraft()}
          />
        </label>
        <label className="check-label">
          <input
            type="checkbox"
            checked={draft.eyeCareEnabled}
            onChange={e => patchInstant({ eyeCareEnabled: e.target.checked })}
          />
          {tr(lang, '开启 20-20-20 护眼微提醒（与喝水互斥防堆叠）', 'Enable 20-20-20 eye-care reminders (non-stacking)')}
        </label>
        {draft.eyeCareEnabled && (
          <label>
            {tr(lang, '护眼间隔（分钟）', 'Eye-care interval (min)')}
            <input
              required
              type="number"
              min={5}
              max={180}
              value={draft.eyeCareIntervalMinutes}
              onChange={e => patchDraft({ eyeCareIntervalMinutes: e.target.valueAsNumber })}
              onBlur={() => void flushDraft()}
            />
          </label>
        )}
        <TimePicker label={tr(lang, '喝水开始', 'Start time')} value={draft.hydrationStart} onChange={hydrationStart => patchInstant({ hydrationStart })} />
        <TimePicker label={tr(lang, '喝水结束', 'End time')} value={draft.hydrationEnd} onChange={hydrationEnd => patchInstant({ hydrationEnd })} />
        <label className="check-label">
          <input
            type="checkbox"
            checked={draft.weekdaysOnly}
            onChange={e => patchInstant({ weekdaysOnly: e.target.checked })}
          />
          {tr(lang, '仅工作日提醒', 'Weekdays only')}
        </label>
        <label className="check-label">
          <input
            type="checkbox"
            checked={draft.deferDuringFocus}
            onChange={e => patchInstant({ deferDuringFocus: e.target.checked })}
          />
          {tr(lang, '专注结束后再提醒喝水', 'Defer during focus')}
        </label>
        <label className="check-label">
          <input
            type="checkbox"
            checked={draft.notificationsEnabled}
            onChange={e => patchInstant({ notificationsEnabled: e.target.checked })}
          />
          {tr(lang, '同时发送系统通知', 'Also send OS notifications')}
        </label>
        <p className="helper">
          {s.hydration.paused
            ? tr(lang, '提醒已暂停。', 'Hydration reminders paused.')
            : s.hydration.pending
              ? tr(lang, '等待喝水确认', 'Waiting for water check-in')
              : tr(lang, `下一次计划：${clock(s.hydration.nextAt)}`, `Next reminder: ${clock(s.hydration.nextAt)}`)}
        </p>
        <button
          type="button"
          className="btn-ghost"
          onClick={() => void send({ op: 'pause_reminders', paused: !s.hydration.paused })}
        >
          {s.hydration.paused ? tr(lang, '恢复提醒', 'Resume') : tr(lang, '暂停提醒', 'Pause')}
        </button>
      </div>

      {dirty && (
        <div className="form-actions unsaved">
          <span className="helper">{tr(lang, '时长修改待确认', 'Unsaved duration changes')}</span>
          <button type="submit" className="btn-sage" disabled={working}>{working ? tr(lang, '正在保存…', 'Saving…') : tr(lang, '保存设置', 'Save')}</button>
        </div>
      )}
    </form>
  );
}
