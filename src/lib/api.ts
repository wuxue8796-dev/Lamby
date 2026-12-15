// 2026-11-30：所有桌面数据与命令的唯一调用入口；浏览器预览明确只读。
// 2026-12-03：新增 Claude Code 接入、提醒历史、全部已读与原生开机自启桌面调用入口。
import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Action, AgentActivity, CustomSkin, DiagnosticsSnapshot, DockEdge, ExternalAlert, HitRect, IntegrationConfig, IntegrationStatus, IntegrationTool, Snapshot } from './types';
import { previewSnapshot } from './preview';
export const desktop = isTauri();
export const preview = !desktop && import.meta.env.DEV && new URLSearchParams(location.search).has('preview');
export async function getSnapshot(): Promise<Snapshot> {
  if (preview) return previewSnapshot(new URLSearchParams(location.search).get('skin') === 'pixel' ? 'pixel' : 'bongo');
  if (!desktop) throw new Error('请通过桌面客户端打开羊小隅。开发时运行 pnpm desktop。');
  return invoke<Snapshot>('get_snapshot');
}
export async function dispatch(action: Action): Promise<Snapshot> {
  if (!desktop) throw new Error('这是只读外观预览，请在桌面客户端中保存和计时。');
  return invoke<Snapshot>('dispatch', { action });
}
export async function onEvent<T>(name: string, handler: (value: T) => void): Promise<() => void> {
  if (!desktop) return () => {};
  return listen<T>(name, ({ payload }) => handler(payload));
}
export async function layout(width: number, height: number): Promise<void> {
  if (desktop) await invoke('set_layout', { width, height });
}
// 2026-12-14：上报可见交互区域，供桌面端动态开启透明空白区点击穿透。
export async function setHitRegions(regions: HitRect[], passthroughEnabled: boolean): Promise<void> {
  if (desktop) await invoke('set_hit_regions', { regions, passthroughEnabled });
}
// 2026-12-14：查询本机实时传感与点击穿透诊断信息。
export async function getDiagnostics(): Promise<DiagnosticsSnapshot | null> {
  return desktop ? invoke<DiagnosticsSnapshot>('get_diagnostics') : null;
}
// 2026-12-14：列出本地自定义皮肤包及打开皮肤包目录。
export async function listCustomSkins(): Promise<CustomSkin[]> {
  return desktop ? invoke<CustomSkin[]>('list_custom_skins') : [];
}
export async function openSkinsFolder(): Promise<string | null> {
  if (!desktop) return null;
  return invoke<string>('open_skins_folder');
}
// 2026-12-15：一键导入 .zip / .lambyskin 皮肤包与生成规范模板目录。
export async function importSkinZip(): Promise<CustomSkin[] | null> {
  if (!desktop) throw new Error('导入皮肤包需要在桌面客户端中操作。');
  const { open } = await import('@tauri-apps/plugin-dialog');
  const path = await open({
    filters: [{ name: 'Lamby 皮肤包', extensions: ['zip', 'lambyskin'] }],
    multiple: false,
    directory: false,
  });
  return path ? invoke<CustomSkin[]>('import_skin_zip', { path }) : null;
}
export async function createSkinTemplate(): Promise<string | null> {
  if (!desktop) return null;
  return invoke<string>('create_skin_template');
}
// 2026-12-07：查询主窗口当前贴靠的屏幕边缘（用于边缘半隐 Peek 交互）。
export async function getDockEdge(): Promise<DockEdge> {
  return desktop ? invoke<DockEdge>('get_dock_edge') : null;
}
export async function keyboardPermission(request = false): Promise<boolean> {
  return desktop ? invoke<boolean>('keyboard_permission', { request }) : false;
}
export async function backup(kind: 'export' | 'import'): Promise<Snapshot | null> {
  if (!desktop) throw new Error('备份需要在桌面客户端中操作。');
  const { open, save } = await import('@tauri-apps/plugin-dialog');
  const filters = [{ name: 'Lamby 备份', extensions: ['json'] }];
  if (kind === 'export') {
    const path = await save({ filters, defaultPath: 'Lamby-backup.json' });
    if (path) await invoke('export_backup', { path });
    return null;
  }
  const path = await open({ filters, multiple: false, directory: false });
  return path ? invoke<Snapshot>('import_backup', { path }) : null;
}

// 2026-11-30：发音通过系统离线语音合成，不上传词条内容。
export async function speak(text:string):Promise<void>{
 if(desktop) return invoke('speak',{text});
 if(!('speechSynthesis' in window))throw new Error('此环境没有可用的语音，请在 macOS 客户端听发音。');
 const utterance=new SpeechSynthesisUtterance(text);utterance.lang='en-US';utterance.rate=0.85;window.speechSynthesis.cancel();window.speechSynthesis.speak(utterance);
}

// 2026-12-01：外部任务提醒与跨电脑路径配置统一桌面调用入口。
const defaultIntegrationStatus: IntegrationStatus = {
  config: {
    enabled: true, herdrWatch: true, customHerdrBin: '', customCodexConfig: '', customGeminiHooks: '',
    customClaudeSettings: '', customCursorHooks: '', customOpencodePlugin: '', passiveSessionWatch: false,
  },
  notifyScript: 'lamby-notify', herdrBin: null, herdrRunning: false,
  codexConfigPath: '~/.codex/config.toml', codexDetected: false, codexConnected: false,
  geminiHooksPath: '~/.gemini/config/hooks.json', geminiDetected: false, geminiConnected: false,
  claudeSettingsPath: '~/.claude/settings.json', claudeDetected: false, claudeConnected: false,
  cursorHooksPath: '~/.cursor/hooks.json', cursorDetected: false, cursorConnected: false,
  opencodePluginPath: '~/.config/opencode/plugins/lamby-notify.js', opencodeDetected: false, opencodeConnected: false,
};
export async function getExternalAlerts(): Promise<ExternalAlert[]> {
  return desktop ? invoke<ExternalAlert[]>('get_external_alerts') : [];
}
export async function dismissExternalAlert(id: string): Promise<ExternalAlert[]> {
  return desktop ? invoke<ExternalAlert[]>('dismiss_external_alert', { id }) : [];
}
export async function dismissAllExternalAlerts(): Promise<ExternalAlert[]> {
  return desktop ? invoke<ExternalAlert[]>('dismiss_all_external_alerts') : [];
}
export async function getExternalAlertHistory(): Promise<ExternalAlert[]> {
  return desktop ? invoke<ExternalAlert[]>('get_external_alert_history') : [];
}
export async function clearExternalAlertHistory(): Promise<ExternalAlert[]> {
  return desktop ? invoke<ExternalAlert[]>('clear_external_alert_history') : [];
}
export async function getAgentActivity(): Promise<AgentActivity> {
  return desktop ? invoke<AgentActivity>('get_agent_activity') : { workingCount: 0, workingApps: [], workingItems: [] };
}
export async function focusExternalAlert(id: string, terminalId?: string | null, appName?: string | null, cwd?: string | null): Promise<ExternalAlert[]> {
  if (!desktop) return [];
  return invoke<ExternalAlert[]>('focus_external_alert', { id, terminalId: terminalId ?? null, appName: appName ?? null, cwd: cwd ?? null });
}
export async function focusWorkingAgent(terminalId?: string | null, appName?: string | null, cwd?: string | null): Promise<void> {
  if (!desktop) return;
  await invoke('focus_working_agent', { terminalId: terminalId ?? null, appName: appName ?? null, cwd: cwd ?? null });
}
export async function getIntegrations(): Promise<IntegrationStatus> {
  return desktop ? invoke<IntegrationStatus>('get_integrations') : defaultIntegrationStatus;
}
export async function saveIntegrationConfig(config: IntegrationConfig): Promise<IntegrationStatus> {
  if (!desktop) throw new Error('外部提醒配置需要在桌面客户端中保存。');
  return invoke<IntegrationStatus>('save_integration_config', { config });
}
export async function setToolIntegration(tool: IntegrationTool, connect: boolean): Promise<IntegrationStatus> {
  if (!desktop) throw new Error('接入工具需要在桌面客户端中操作。');
  return invoke<IntegrationStatus>('set_tool_integration', { tool, connect });
}
export async function sendTestExternalAlert(): Promise<ExternalAlert[]> {
  if (!desktop) throw new Error('测试提醒需要在桌面客户端中触发。');
  return invoke<ExternalAlert[]>('send_test_external_alert');
}
// 2026-12-03：原生开机自启查询与切换入口。
export async function getAutostart(): Promise<boolean> {
  return desktop ? invoke<boolean>('get_autostart') : false;
}
export async function setAutostart(enabled: boolean): Promise<boolean> {
  if (!desktop) throw new Error('开机自启需要在桌面客户端中设置。');
  return invoke<boolean>('set_autostart', { enabled });
}
// 2026-12-01：全屏休息遮罩预览与关闭统一桌面调用入口。
export async function previewBreakOverlay(): Promise<void> {
  if (!desktop) throw new Error('全屏遮罩预览需要在桌面客户端中使用。');
  await invoke('preview_break_overlay');
}
export async function closeBreakOverlay(): Promise<void> {
  if (desktop) await invoke('close_break_overlay');
}
