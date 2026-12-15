// 2026-11-30：只处理显示格式，不推断任务归属和业务累计值。
// 2026-12-03：日期与倒数天数格式统一支持中英文（zh / en），默认保持简体中文兼容。
import type { Language } from './types';

export function timer(seconds: number): string {
  const value = Math.max(0, Math.floor(seconds));
  return `${String(Math.floor(value / 60)).padStart(2, '0')}:${String(value % 60).padStart(2, '0')}`;
}
export function duration(seconds: number): string {
  if (seconds > 0 && seconds < 60) return `${seconds}s`;
  return `${Math.floor(seconds / 60)}m`;
}
// 2026-12-14：格式化单次 AI 任务耗时（如 42s / 2m 14s / 1h 05m），仅做纯展示格式化。
export function alertDuration(seconds?: number | null): string {
  if (!seconds || !Number.isFinite(seconds) || seconds < 1) return '';
  const total = Math.floor(seconds);
  if (total < 60) return `${total}s`;
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  if (h > 0) return m > 0 ? `${h}h ${m}m` : `${h}h`;
  return s > 0 ? `${m}m ${s}s` : `${m}m`;
}
export function dateLabel(date: string | null, today: string, lang: Language = 'zh'): string {
  if (!date) return lang === 'en' ? 'Inbox' : '待安排';
  if (date === today) return lang === 'en' ? 'Today' : '今天';
  return new Intl.DateTimeFormat(lang === 'en' ? 'en-US' : 'zh-CN', { month: 'numeric', day: 'numeric', weekday: 'short' }).format(new Date(`${date}T12:00:00`));
}
// 2026-12-01：空值或非法时间字符串安全兜底为空串，避免渲染气泡时间报错。
export function clock(iso: string): string {
  if (!iso) return '';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return '';
  return new Intl.DateTimeFormat('zh-CN', { hour: '2-digit', minute: '2-digit', hour12: false }).format(d);
}
// 2026-12-01：农历月日中文显示与距离天数格式（仅负责显示，日期换算由 Rust 统一完成）。
export const LUNAR_MONTHS = ['正月', '二月', '三月', '四月', '五月', '六月', '七月', '八月', '九月', '十月', '冬月', '腊月'] as const;
export const LUNAR_DAYS = [
  '初一', '初二', '初三', '初四', '初五', '初六', '初七', '初八', '初九', '初十',
  '十一', '十二', '十三', '十四', '十五', '十六', '十七', '十八', '十九', '二十',
  '廿一', '廿二', '廿三', '廿四', '廿五', '廿六', '廿七', '廿八', '廿九', '三十',
] as const;
export function lunarLabel(month?: number | null, day?: number | null, lang: Language = 'zh'): string {
  if (!month || !day) return '';
  if (lang === 'en') return `M${month} D${day}`;
  const m = LUNAR_MONTHS[month - 1];
  const d = LUNAR_DAYS[day - 1];
  return m && d ? `${m}${d}` : '';
}
export function daysUntilLabel(date: string | null | undefined, today: string, lang: Language = 'zh'): string {
  if (!date) return '';
  const diff = Math.round((new Date(`${date}T12:00:00`).getTime() - new Date(`${today}T12:00:00`).getTime()) / 86400000);
  if (Number.isNaN(diff)) return '';
  if (diff === 0) return lang === 'en' ? 'Today' : '今天';
  if (diff === 1) return lang === 'en' ? 'Tomorrow' : '明天';
  if (diff > 1) return lang === 'en' ? `In ${diff}d` : `还有 ${diff} 天`;
  return '';
}
