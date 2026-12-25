import { blinkHeight, drawBlink, drawSpecimen, eye } from '../../src/lib/specimen-motion';

export const fps = 16;

export const clips = {
  idle: { label: 'Idle', description: 'Slow drift, soft swaying and a double blink.', frames: 96 },
  blink: { label: 'Blink study', description: 'The eyelid closes, holds, then opens.', frames: 44 },
  tendrils: { label: 'Tendril wave', description: 'Three separate waves travel down to the tips.', frames: 64 },
  tracking: { label: 'Eye tracking', description: 'Move over the chamber to steer the eye.', frames: 72 },
  pulse: { label: 'Spore pulse', description: 'The eye contracts and releases a ring of spores.', frames: 80 },
} as const;

export type Clip = keyof typeof clips;
type Point = { x: number; y: number };

const TAU = Math.PI * 2;
const spores = [
  [0.16, 28], [0.52, 35], [0.88, 27], [1.27, 38], [1.65, 31], [2.03, 35],
  [2.45, 31], [2.87, 39], [3.22, 30], [3.66, 37], [4.15, 26], [4.62, 34],
  [5.03, 30], [5.42, 37], [5.83, 29],
] as const;

export function createRenderer(canvas: HTMLCanvasElement, sprite: HTMLImageElement) {
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new Error('Canvas rendering is unavailable.');
  ctx.imageSmoothingEnabled = false;

  function drawEye(x: number, y: number, height: number, gaze: Point, glow: number) {
    const left = x + eye.x;
    const top = y + eye.y;
    if (height < eye.h) {
      drawBlink(ctx, sprite, x, y, height);
      return;
    }
    if (!gaze.x && !gaze.y && !glow) return;
    ctx.fillStyle = '#bbe819';
    ctx.fillRect(left + 3, top + 3, 4, 3);
    ctx.fillStyle = glow ? '#ecffac' : '#d5f44c';
    ctx.fillRect(left + 3, top + 2, 4, 1);
    ctx.fillStyle = '#230e26';
    ctx.fillRect(left + 3 + gaze.x, top + 3 + gaze.y, 4, 3);
    ctx.fillStyle = '#120918';
    ctx.fillRect(left + 4 + gaze.x, top + 3 + gaze.y, 2, 2);
  }

  function drawSpores(x: number, y: number, frame: number, phase: number) {
    const cx = x + 31;
    const cy = y + 27;
    const release = Math.max(0, (frame - 23) / 44);
    ctx.fillStyle = '#b5aa5d';
    if (frame > 23 && release < 1) {
      ctx.globalAlpha = (1 - release) * 0.7;
      for (const [angle, reach] of spores) {
        const radius = 9 + release * reach;
        const px = Math.round(cx + Math.cos(angle + release * 0.55) * radius);
        const py = Math.round(cy + Math.sin(angle + release * 0.55) * radius);
        ctx.fillRect(px, py, 1, 1);
      }
    } else if (frame < 23) {
      ctx.globalAlpha = 0.33;
      for (let i = 0; i < 6; i++) {
        const angle = i * TAU / 6 + phase;
        const radius = 18 - frame * 0.42;
        ctx.fillRect(Math.round(cx + Math.cos(angle) * radius), Math.round(cy + Math.sin(angle) * radius), 1, 1);
      }
    }
    ctx.globalAlpha = 1;
  }

  return (clip: Clip, frame: number, pointer: Point | null, grid: boolean) => {
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    const phase = frame * TAU / clips[clip].frames;
    if (grid) {
      ctx.fillStyle = '#bda3cc30';
      for (let x = 0; x < canvas.width; x += 8) ctx.fillRect(x, 0, 1, canvas.height);
      for (let y = 0; y < canvas.height; y += 8) ctx.fillRect(0, y, canvas.width, 1);
    }

    const drift = clip === 'blink' ? 0 : Math.round(Math.sin(phase) * 2);
    const recoil = clip === 'pulse' && frame >= 23 ? Math.max(0, 4 - Math.floor((frame - 23) / 2)) : 0;
    const x = 33 + Math.round(Math.sin(phase) * 1.5);
    const y = 23 - drift - recoil;
    const amplitude = clip === 'tendrils' ? 8 : clip === 'pulse' ? 3 + recoil : 2.25;
    drawSpecimen(ctx, sprite, x, y, phase * (clip === 'tendrils' ? 2 : 1), amplitude);
    const closure = clip === 'blink' ? blinkHeight(frame, 12)
      : clip === 'idle' ? Math.min(blinkHeight(frame, 45), blinkHeight(frame, 56))
      : clip === 'tracking' ? blinkHeight(frame, 52)
      : clip === 'pulse' ? blinkHeight(frame, 18)
      : eye.h;
    const target = pointer ?? { x: Math.sin(phase), y: Math.sin(phase * 2) * 0.45 };
    const gaze = clip === 'tracking' ? { x: Math.round(target.x * 2), y: Math.round(target.y) } : { x: 0, y: 0 };
    drawEye(x, y, closure, gaze, clip === 'pulse' && frame > 12 && frame < 32 ? 1 : 0);
    if (clip === 'pulse') drawSpores(x, y, frame, phase);
  };
}
