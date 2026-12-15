// 2026-12-14：从 SettingsPanel 拆出「外观」分组 Tab，新增本地自定义皮肤包选择与目录快捷入口。
import type { CustomSkin, Language, Settings, Snapshot } from '../../lib/types';
import { createSkinTemplate, importSkinZip, keyboardPermission, openSkinsFolder } from '../../lib/api';
import { tr } from '../../lib/i18n';
import { Pet } from '../Pet';

export function AppearanceTab({
  snapshot: s,
  draft,
  lang,
  autostart,
  permission,
  working,
  customSkins,
  onRefreshSkins,
  onToggleAutostart,
  onPermissionChange,
  onNotice,
  onError,
  patchInstant,
}: {
  snapshot: Snapshot;
  draft: Settings;
  lang: Language;
  autostart: boolean;
  permission: boolean | null;
  working: boolean;
  customSkins: CustomSkin[];
  onRefreshSkins?: () => void;
  onToggleAutostart: (enabled: boolean) => Promise<void>;
  onPermissionChange: (allowed: boolean) => void;
  onNotice: (msg: string) => void;
  onError: (msg: string) => void;
  patchInstant: (part: Partial<Settings>, message?: string) => void;
}) {
  return (
    <div role="tabpanel" aria-label={tr(lang, '外观设置', 'Appearance settings')}>
      <div className="section-title">{tr(lang, '换个小羊陪你', 'Choose your sheep')}</div>
      <div className="skin-options">
        {(['pixel', 'bongo'] as const).map(skin => (
          <button
            key={skin}
            type="button"
            className={`skin-option ${s.settings.skin === skin ? 'selected' : ''}`}
            aria-pressed={s.settings.skin === skin}
            onClick={() => patchInstant({ skin }, tr(lang, '形象已切换。', 'Companion switched.'))}
          >
            <Pet skin={skin} size={skin === 'pixel' ? 50 : 58} />
            <span>{skin === 'pixel' ? tr(lang, '像素羊宝宝', 'Pixel Sheep') : tr(lang, '敲键盘小羊', 'Typing Sheep')}</span>
          </button>
        ))}
        {customSkins.map(cs => (
          <button
            key={cs.id}
            type="button"
            className={`skin-option ${s.settings.skin === cs.id ? 'selected' : ''}`}
            aria-pressed={s.settings.skin === cs.id}
            onClick={() => patchInstant({ skin: cs.id }, tr(lang, `已切换至「${cs.name}」。`, `Switched to "${cs.name}".`))}
          >
            <Pet skin={cs.id} customSkins={customSkins} size={58} />
            <span>{cs.name}</span>
          </button>
        ))}
      </div>
      <div className="inline-actions skin-pack-bar">
        <button
          type="button"
          className="text-button"
          onClick={() => {
            void importSkinZip()
              .then(list => {
                if (list) {
                  onRefreshSkins?.();
                  onNotice(tr(lang, '皮肤包已导入，可直接点击选用。', 'Skin pack imported and ready to use.'));
                }
              })
              .catch(e => onError(String(e)));
          }}
        >
          {tr(lang, '导入 .zip 皮肤包', 'Import .zip pack')}
        </button>
        <button
          type="button"
          className="text-button"
          onClick={() => {
            void createSkinTemplate()
              .then(dir => {
                if (dir) onNotice(tr(lang, '已生成皮肤模板目录，替换 idle.png 后点刷新即可。', 'Template created — drop your idle.png and refresh.'));
              })
              .catch(e => onError(String(e)));
          }}
        >
          {tr(lang, '生成模板', 'Template')}
        </button>
        <button
          type="button"
          className="text-button"
          onClick={() => {
            void openSkinsFolder()
              .then(dir => {
                if (dir) onNotice(tr(lang, `已打开皮肤目录，放入 skin.json 与图片后点击刷新即可。`, `Opened skins folder. Drop skin.json + PNGs and click Refresh.`));
              })
              .catch(e => onError(String(e)));
          }}
        >
          {tr(lang, '皮肤目录', 'Folder')}
        </button>
        {onRefreshSkins && (
          <button
            type="button"
            className="text-button"
            onClick={() => {
              onRefreshSkins();
              onNotice(tr(lang, '已重新扫描本地皮肤包。', 'Custom skins refreshed.'));
            }}
          >
            {tr(lang, '刷新', 'Refresh')}
          </button>
        )}
      </div>

      <div className="settings-section">
        <div className="section-title">{tr(lang, '语言与桌面形态', 'Language & Desktop')}</div>
        <div className="lang-row">
          <span>{tr(lang, '界面语言', 'Language')}</span>
          <div className="lang-switch" role="group" aria-label={tr(lang, '界面语言', 'Language')}>
            <button
              type="button"
              className={lang === 'zh' ? 'active' : ''}
              aria-pressed={lang === 'zh'}
              onClick={() => patchInstant({ language: 'zh' }, '已切换为简体中文。')}
            >
              简体中文
            </button>
            <button
              type="button"
              className={lang === 'en' ? 'active' : ''}
              aria-pressed={lang === 'en'}
              onClick={() => patchInstant({ language: 'en' }, 'Switched to English.')}
            >
              English
            </button>
          </div>
        </div>
        <label>
          {tr(lang, '收起时显示', 'Collapsed style')}
          <select
            value={draft.compactMode}
            onChange={e => patchInstant({ compactMode: e.target.value as Settings['compactMode'] })}
          >
            <option value="pet">{tr(lang, '独立小羊', 'Standalone Pet')}</option>
            <option value="capsule">{tr(lang, '待办胶囊', 'Compact Capsule')}</option>
          </select>
        </label>
        <label className="check-label">
          <input
            type="checkbox"
            checked={draft.alwaysOnTop}
            onChange={e => patchInstant({ alwaysOnTop: e.target.checked })}
          />
          {tr(lang, '始终置顶', 'Always on top')}
        </label>
        <label className="check-label">
          <input
            type="checkbox"
            checked={autostart}
            disabled={working}
            onChange={e => void onToggleAutostart(e.target.checked)}
          />
          {tr(lang, '开机自动启动羊小隅', 'Launch Lamby at login')}
        </label>
        <label className="check-label">
          <input
            type="checkbox"
            checked={draft.edgePeek}
            onChange={e => patchInstant({ edgePeek: e.target.checked })}
          />
          {tr(lang, '拖到屏幕左/右/顶边框自动吸附成小图标（点击展开）', 'Snap into a mini icon at left/right/top screen edges (click to expand)')}
        </label>
        <label className="check-label">
          <input
            type="checkbox"
            checked={draft.trayStatusEnabled}
            onChange={e => patchInstant({ trayStatusEnabled: e.target.checked })}
          />
          {tr(lang, '顶部菜单栏显示精简状态（专注分钟 / AI 运行数 / !）', 'Show compact live status in menu bar (focus min / AI count / !)')}
        </label>
      </div>

      <div className="settings-section">
        <div className="section-title">{tr(lang, '全局快捷键（零权限）', 'Global Shortcuts')}</div>
        <label className="check-label">
          <input
            type="checkbox"
            checked={draft.globalShortcuts}
            onChange={e => patchInstant({ globalShortcuts: e.target.checked })}
          />
          {tr(lang, '启用全局快捷键', 'Enable global shortcuts')}
        </label>
        <div className="shortcut-grid" aria-label={tr(lang, '快捷键列表', 'Shortcut list')}>
          {(() => {
            const isMac = typeof navigator === 'undefined' || /Mac/i.test(navigator.platform || navigator.userAgent || 'Mac');
            const mod = isMac ? '⌥⇧' : 'Alt+Shift+';
            return (
              <>
                <div className="shortcut-item"><span>{tr(lang, '展开 / 收起面板', 'Toggle panel')}</span><kbd>{mod}L</kbd></div>
                <div className="shortcut-item"><span>{tr(lang, '快速专注 / 暂停', 'Quick focus / pause')}</span><kbd>{mod}F</kbd></div>
                <div className="shortcut-item"><span>{tr(lang, '切换会议免打扰', 'Toggle meeting DND')}</span><kbd>{mod}D</kbd></div>
              </>
            );
          })()}
        </div>
      </div>

      <div className="settings-section">
        <div className="section-title">{tr(lang, '敲键盘互动', 'Typing Reaction')}</div>
        <label className="check-label">
          <input
            type="checkbox"
            checked={draft.keyboardReaction}
            onChange={e => patchInstant({ keyboardReaction: e.target.checked })}
          />
          {tr(lang, '在其他应用打字时，小羊跟着敲键盘', 'React to typing across all apps')}
        </label>
        {permission === false && (draft.keyboardReaction || s.settings.keyboardReaction) && (
          <p className="helper">
            {tr(
              lang,
              '跨应用打字尚未生效：更新安装包后，如系统设置中已勾选 Lamby，请先在「隐私与安全性 → 输入监控」选中 Lamby 点「-」移除再重新添加，并完全退出重开羊小隅。',
              'Global typing inactive: after reinstalling an ad-hoc build, remove and re-add Lamby under System Settings → Privacy & Security → Input Monitoring, then restart Lamby.',
            )}
          </p>
        )}
        <div className="inline-actions">
          {permission === false && (
            <button
              className="btn-ghost"
              type="button"
              onClick={async () => {
                try {
                  const allowed = await keyboardPermission(true);
                  onPermissionChange(allowed);
                  onNotice(
                    allowed
                      ? tr(lang, '键盘联动权限已开启。', 'Input Monitoring granted.')
                      : tr(lang, '请在系统设置 → 隐私与安全性 → 输入监控中允许 Lamby；若之前已勾选，请点「-」移除后重新添加并重开应用，再点击检查权限。', 'Allow Lamby in System Settings → Privacy & Security → Input Monitoring, then restart and re-check.'),
                  );
                } catch (e) {
                  onError(String(e));
                }
              }}
            >
              {tr(lang, '允许输入监控', 'Grant Input Monitoring')}
            </button>
          )}
          <button
            className="text-button"
            type="button"
            onClick={async () => {
              try {
                const allowed = await keyboardPermission();
                onPermissionChange(allowed);
                onNotice(
                  allowed
                    ? tr(lang, '权限已开启。', 'Permission active.')
                    : tr(lang, '输入监控尚未生效。如系统设置中已勾选，请先在「隐私与安全性 → 输入监控」点「-」移除 Lamby 再重新添加，并完全退出重开羊小隅；其他功能仍可正常使用。', 'Input Monitoring is not active yet. All other features work normally.'),
                );
              } catch (e) {
                onError(String(e));
              }
            }}
          >
            {tr(lang, '检查权限', 'Check permission')}
          </button>
        </div>
      </div>
    </div>
  );
}
