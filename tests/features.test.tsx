// 2026-11-30：覆盖自定义日期、时间及英文翻卡，验证用户可见行为。
import React from 'react';
import {afterEach,expect,it,vi} from 'vitest';
import {cleanup,render,screen} from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import {DatePicker} from '../src/components/DatePicker';
import {RoutineDayEditor,RoutinePanel} from '../src/components/RoutinePanel';
import {TimePicker} from '../src/components/TimePicker';
import {VocabularyPanel} from '../src/components/VocabularyPanel';
import {previewSnapshot} from '../src/lib/preview';
vi.mock('../src/lib/api',()=>({speak:vi.fn().mockResolvedValue(undefined)}));
afterEach(cleanup);
it('自定义日历跨月选择，清空返回待安排',async()=>{const change=vi.fn();render(<DatePicker label="计划日期" value="2026-11-30" today="2026-11-30" onChange={change}/>);await userEvent.click(screen.getByRole('button',{name:'计划日期'}));await userEvent.click(screen.getByLabelText('下个月'));await userEvent.click(screen.getByLabelText('2026-12-02'));expect(change).toHaveBeenCalledWith('2026-12-02');await userEvent.click(screen.getByRole('button',{name:'计划日期'}));await userEvent.click(screen.getByText('待安排'));expect(change).toHaveBeenCalledWith(null);});
it('时间控件可用键盘输入并选择快捷时间',async()=>{const change=vi.fn();render(<TimePicker label="计划时间" value="09:00" onChange={change}/>);await userEvent.clear(screen.getByLabelText('计划时间'));await userEvent.type(screen.getByLabelText('计划时间'),'21:30');await userEvent.tab();expect(change).toHaveBeenCalledWith('21:30');});
it('复习必须先揭晓释义，评分通过共享后端动作',async()=>{const s=previewSnapshot();const send=vi.fn().mockResolvedValue(true);render(<VocabularyPanel snapshot={s} send={send} busy={false} onError={vi.fn()}/>);await userEvent.click(screen.getByText('开始复习'));expect(screen.queryByText('习惯')).toBeNull();expect(screen.queryByRole('button',{name:'记住'})).toBeNull();await userEvent.click(screen.getByText('查看释义'));expect(screen.getByText('习惯')).toBeTruthy();await userEvent.click(screen.getByRole('button',{name:'记住'}));expect(send).toHaveBeenCalledWith({op:'review_word',id:'habit',grade:'remember'});});

// 2026-11-30：无效时间不能静默保存为旧值。
it('当天时间不完整时阻止保存',async()=>{const send=vi.fn().mockResolvedValue(true);render(<RoutineDayEditor day={{ruleId:'r',taskId:'t',title:'小说',date:'2026-11-30',time:'20:00',status:'pending'}} send={send} onClose={vi.fn()}/>);await userEvent.clear(screen.getByLabelText('当天时间'));await userEvent.type(screen.getByLabelText('当天时间'),'22:3');await userEvent.click(screen.getByText('保存时间 · 设为待完成'));expect(send).not.toHaveBeenCalled();});

// 2026-12-01：固定计划页去除底部重复「今天的计划」，记录视图独立切换，卡片角标可调当天记录。
it('固定计划默认不展示重复的今天的计划，支持查看记录与卡片今日角标调整',async()=>{
  const s=previewSnapshot();
  s.routines={
    plans:[{id:'r1',draft:{title:'每日写作练习',note:'',startDate:'2026-11-28',time:'12:00',weekdays:[1,2,3,4,5,6,7],focusMinutes:5,remind:true,active:true},expected:6,completed:0,skipped:1}],
    days:[
      {ruleId:'r1',taskId:'t1',date:'2026-11-30',title:'每日写作练习',time:'12:00',status:'skipped'},
      {ruleId:'r1',taskId:null,date:'2026-11-29',title:'每日写作练习',time:'12:00',status:'completed'},
    ],
  };
  const send=vi.fn().mockResolvedValue(true);
  render(<RoutinePanel snapshot={s} send={send} busy={false}/>);
  expect(screen.queryByText('今天的计划')).toBeNull();
  expect(screen.getByText('每日写作练习')).toBeTruthy();
  const badge=screen.getByRole('button',{name:'今日已跳过'});
  await userEvent.click(badge);
  expect(screen.getByRole('button',{name:'这一天的记录'})).toBeTruthy();
  expect(screen.queryByLabelText('关闭记录')).toBeNull();
  await userEvent.click(screen.getByRole('button',{name:'这一天的记录'}));
  await userEvent.click(screen.getByRole('button',{name:'查看记录'}));
  expect(screen.getByRole('button',{name:'近两周记录'})).toBeTruthy();
  expect(screen.getByText(/11\/29周日 · 12:00/)).toBeTruthy();
  await userEvent.click(screen.getByRole('button',{name:/11\/29周日 · 12:00/}));
  expect(screen.getByRole('button',{name:'这一天的记录'})).toBeTruthy();
  await userEvent.click(screen.getByRole('button',{name:'这一天的记录'}));
  await userEvent.click(screen.getByRole('button',{name:'近两周记录'}));
  expect(screen.getByText('每天，留一点进展')).toBeTruthy();
});

// 2026-12-01：英文页方案一将提醒设置与复习记录归位复习卡片，低频项收纳至更多菜单，子页统一使用 SubpageHeader。
it('英文页方案一交互：铃铛进提醒设置、已复习进记录、更多菜单收纳低频项并支持Escape关闭',async()=>{
  const s=previewSnapshot();
  const send=vi.fn().mockResolvedValue(true);
  const {container}=render(<VocabularyPanel snapshot={s} send={send} busy={false} onError={vi.fn()}/>);
  expect(container.querySelector('.word-tools')).toBeNull();
  expect(screen.queryByRole('menu',{name:'词库更多操作'})).toBeNull();
  await userEvent.click(screen.getByRole('button',{name:'复习提醒设置'}));
  expect(screen.getByRole('button',{name:'复习提醒设置'})).toBeTruthy();
  await userEvent.click(screen.getByRole('button',{name:'复习提醒设置'}));
  await userEvent.click(screen.getByRole('button',{name:/今日已复习 0/}));
  expect(screen.getByRole('button',{name:'复习记录'})).toBeTruthy();
  await userEvent.click(screen.getByRole('button',{name:'复习记录'}));
  const more=screen.getByRole('button',{name:'更多操作'});
  await userEvent.click(more);
  expect(screen.getByRole('menu',{name:'词库更多操作'})).toBeTruthy();
  await userEvent.keyboard('{Escape}');
  expect(screen.queryByRole('menu',{name:'词库更多操作'})).toBeNull();
  expect(document.activeElement).toBe(more);
  await userEvent.click(more);
  await userEvent.click(screen.getByRole('menuitem',{name:/批量收录/}));
  expect(screen.getByRole('button',{name:'批量收录'})).toBeTruthy();
  expect(screen.getByLabelText('批量英文词条')).toBeTruthy();
  await userEvent.click(screen.getByRole('button',{name:'批量收录'}));
  await userEvent.click(screen.getByRole('button',{name:'更多操作'}));
  await userEvent.click(screen.getByRole('menuitem',{name:/已归档/}));
  expect(screen.getByText('还没有已归档的英文')).toBeTruthy();
  await userEvent.click(screen.getByRole('button',{name:'返回在学'}));
  expect(screen.getByText('我的英文')).toBeTruthy();
  await userEvent.click(screen.getByRole('button',{name:'更多操作'}));
  await userEvent.click(screen.getByRole('menuitem',{name:/提醒设置/}));
  expect(screen.getByRole('button',{name:'复习提醒设置'})).toBeTruthy();
});
