// 2026-11-30：统一导航验证视图切换、收起和键盘操作，确保去掉第二排后入口完整。
import React, {useState} from 'react';
import {afterEach,expect,it,vi} from 'vitest';
import {cleanup,render,screen} from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import {TaskNavigation} from '../src/App';
import {TaskPanel} from '../src/components/TaskPanel';
import {previewSnapshot} from '../src/lib/preview';
import type {View} from '../src/lib/types';
vi.mock('../src/lib/api',()=>({desktop:false,preview:false}));
afterEach(cleanup);
function Harness(){const [section,setSection]=useState<'tasks'|'routines'|'words'>('tasks');const [view,setView]=useState<View>('today');return <><TaskNavigation section={section} view={view} onSectionChange={setSection} onViewChange={setView}/>{section==='tasks'&&<TaskPanel snapshot={previewSnapshot()} view={view} onViewChange={setView} send={vi.fn().mockResolvedValue(true)} busy={false} onFocus={vi.fn()}/>}</>;}
it('单排导航通过下拉切换全部待办视图，并保留跨模块选择',async()=>{render(<Harness/>);expect(screen.queryByRole('navigation',{name:'任务视图'})).toBeNull();await userEvent.click(screen.getByRole('button',{name:'待办 · 今天'}));expect(screen.getAllByRole('menuitemradio')).toHaveLength(5);await userEvent.click(screen.getByRole('menuitemradio',{name:'节日与纪念'}));expect(screen.getByRole('button',{name:'待办 · 节日与纪念'}).getAttribute('aria-pressed')).toBe('true');await userEvent.click(screen.getByRole('button',{name:'待办 · 节日与纪念'}));await userEvent.click(screen.getByRole('menuitemradio',{name:'待安排'}));expect(screen.queryByRole('menu')).toBeNull();expect(screen.getByRole('button',{name:'待办 · 待安排'}).getAttribute('aria-pressed')).toBe('true');await userEvent.click(screen.getByRole('button',{name:'英文'}));await userEvent.click(screen.getByRole('button',{name:'待办 · 待安排'}));expect(screen.getByRole('menuitemradio',{name:'待安排'}).getAttribute('aria-checked')).toBe('true');});
it('菜单支持 Escape 关闭及外部点击关闭',async()=>{render(<Harness/>);const trigger=screen.getByRole('button',{name:'待办 · 今天'});await userEvent.click(trigger);await userEvent.keyboard('{Escape}');expect(screen.queryByRole('menu')).toBeNull();expect(document.activeElement).toBe(trigger);await userEvent.click(trigger);await userEvent.click(screen.getByLabelText('快速新增任务'));expect(screen.queryByRole('menu')).toBeNull();});
it('今日回顾会同步导航标题为已完成',async()=>{render(<Harness/>);await userEvent.click(screen.getByRole('button',{name:'今日回顾'}));expect(screen.getByRole('button',{name:'待办 · 已完成'})).toBeTruthy();expect(screen.getByLabelText('今日小记')).toBeTruthy();});
// 2026-12-03：当固定计划与英文均关闭（仅留待办单模块）时，自动平铺 Tab 一步直达且支持英文界面。
it('仅留待办单模块时自动展开为平铺 Tab，支持中英文一键切换视图', async () => {
  function FlatHarness({ lang = 'zh', showAnniversaries = false }: { lang?: 'zh' | 'en'; showAnniversaries?: boolean }) {
    const [section, setSection] = useState<'tasks' | 'routines' | 'words'>('tasks');
    const [view, setView] = useState<View>('today');
    return <TaskNavigation section={section} view={view} lang={lang} showRoutines={false} showVocabulary={false} showAnniversaries={showAnniversaries} onSectionChange={setSection} onViewChange={setView} />;
  }
  const { rerender } = render(<FlatHarness />);
  expect(screen.queryByRole('button', { name: /待办 ·/ })).toBeNull();
  expect(screen.getByRole('button', { name: '今天' }).getAttribute('aria-pressed')).toBe('true');
  await userEvent.click(screen.getByRole('button', { name: '本周' }));
  expect(screen.getByRole('button', { name: '本周' }).getAttribute('aria-pressed')).toBe('true');
  expect(screen.getByRole('button', { name: '待安排' })).toBeTruthy();
  expect(screen.getByRole('button', { name: '已完成' })).toBeTruthy();

  rerender(<FlatHarness lang="en" showAnniversaries={true} />);
  expect(screen.getByRole('button', { name: 'Today' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Events' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Inbox' })).toBeTruthy();
});
