// 2026-11-30：两套原型素材统一入口，所有界面共用同一形象偏好。
import { getLambySVG } from '../lib/pixel';
import type { Skin } from '../lib/types';
import { useEffect } from 'react';
const bongoFrames = { idle: '/pets/lamby_idle.png', tapL: '/pets/lamby_tapL.png', tapR: '/pets/lamby_tapR.png', cup: '/pets/lamby_cup.png' };
let framesPreloaded = false;
export type PetState = 'idle' | 'tapL' | 'tapR' | 'cup' | 'hop' | 'lying' | 'stretch';
export function Pet({ skin, state = 'idle', size = 104 }: { skin: Skin; state?: PetState; size?: number }) {
  useEffect(() => {
    if (skin === 'bongo' && !framesPreloaded) {
      framesPreloaded = true;
      Object.values(bongoFrames).forEach(src => { const image = new Image(); image.src = src; });
    }
  }, [skin]);
  if (skin === 'pixel') return <span className="pet-art pixel-art" role="img" aria-label="像素小羊" dangerouslySetInnerHTML={{ __html: getLambySVG(state === 'tapL' || state === 'tapR' ? 'idle' : state, size) }} />;
  const frame = state === 'tapL' ? 'tapL' : state === 'tapR' ? 'tapR' : state === 'cup' ? 'cup' : 'idle';
  return <img className={`pet-art bongo-art ${state === 'hop' ? 'lamby-hop' : ''} ${state === 'stretch' ? 'pet-stretch' : ''}`} src={bongoFrames[frame]} width={size} height={Math.round(size * 110 / 128)} alt="敲键盘小羊" draggable={false} />;
}
