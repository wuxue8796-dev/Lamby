// 2026-11-30：按用户要求精简常驻说明小字，保留业务内容与操作反馈。
// 2026-11-30：自定义时间输入兼顾键盘与快捷选择，不调用系统时间弹窗。
import {useState} from 'react';
export function TimePicker({label,value,onChange}:{label:string;value:string;onChange:(v:string)=>void}){
 const [text,setText]=useState(value);const [open,setOpen]=useState(false);const [error,setError]=useState(false);const valid=/^([01]\d|2[0-3]):[0-5]\d$/.test(text);
 return <div className="time-picker"><div className="field-line"><span>{label}</span><div className="time-control"><input aria-label={label} type="text" inputMode="numeric" pattern="([01][0-9]|2[0-3]):[0-5][0-9]" required maxLength={5} placeholder="09:00" value={text} onChange={e=>{setError(false);setText(e.target.value);if(/^([01]\d|2[0-3]):[0-5]\d$/.test(e.target.value))onChange(e.target.value);}} aria-invalid={error} onBlur={()=>{if(!valid)setError(true);}}/><button type="button" aria-label={`${label}快捷选择`} aria-expanded={open} onClick={()=>setOpen(v=>!v)}>⌄</button></div></div>{error&&<p className="helper" role="alert">请填写 HH:MM 时间，例如 09:30</p>}{open&&<div className="time-options" aria-label={`${label}快捷时间`}>{['06:00','08:00','09:00','12:00','14:00','18:00','20:00','21:00','22:00'].map(t=><button type="button" key={t} aria-pressed={value===t} onClick={()=>{setError(false);setText(t);onChange(t);setOpen(false);}}>{t}</button>)}</div>}</div>;
}
