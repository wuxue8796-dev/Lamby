// 2026-12-01：根据窗口参数区分小羊主窗口与全屏休息遮罩窗口。
// 2026-11-30：同一 React 入口承载两套小羊外观。
import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import { BreakOverlay } from './components/BreakOverlay';
import './styles.css';

const params = new URLSearchParams(location.search);
const isBreakOverlay = params.get('overlay') === 'break';
ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    {isBreakOverlay ? <BreakOverlay preview={params.get('preview') === '1'} /> : <App />}
  </React.StrictMode>,
);
