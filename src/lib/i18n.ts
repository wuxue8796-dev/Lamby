// 2026-12-03：中英文双语国际化单一入口（zh / en），零外部依赖，所有前端组件统一由此获取文案。
import type { Language, View } from './types';

export function tr(lang: Language, zh: string, en: string): string {
  return lang === 'en' ? en : zh;
}

export function getViewLabel(lang: Language, view: View, compact = false): string {
  if (lang === 'en') {
    const map: Record<View, string> = {
      today: 'Today',
      week: 'Week',
      upcoming: compact ? 'Events' : 'Celebrations',
      inbox: 'Inbox',
      done: 'Done',
    };
    return map[view];
  }
  const map: Record<View, string> = {
    today: '今天',
    week: '本周',
    upcoming: compact ? '纪念' : '节日与纪念',
    inbox: '待安排',
    done: '已完成',
  };
  return map[view];
}

export function getSourceLabel(lang: Language, source: string): string {
  const base: Record<string, string> = {
    herdr: 'Herdr',
    codex: 'Codex',
    gemini: 'Gemini',
    claude: 'Claude',
    cursor: 'Cursor',
    opencode: 'OpenCode',
    cli: lang === 'en' ? 'Task' : '任务',
  };
  return base[source] ?? source;
}

export function getWeekdays(lang: Language): readonly string[] {
  return lang === 'en'
    ? (['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'] as const)
    : (['一', '二', '三', '四', '五', '六', '日'] as const);
}
