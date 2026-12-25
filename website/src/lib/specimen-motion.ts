// Pixel coordinates in the original 64 × 64 Necrosis sprite.
export const eye = { x: 26, y: 23, w: 10, h: 9 };
const tendrils = [[0, 28], [28, 39], [39, 64]] as const;

const lid = [9, 7, 4, 1, 1, 2, 5, 8, 9];
export const blinkHeight = (frame: number, at: number) => lid[frame - at] ?? eye.h;

export function drawSpecimen(
  ctx: CanvasRenderingContext2D, sprite: HTMLImageElement,
  x: number, y: number, phase: number, amplitude: number,
) {
  ctx.drawImage(sprite, 0, 0, 64, 40, x, y, 64, 40);
  for (const [index, [left, right]] of tendrils.entries()) {
    for (let row = 40; row < 64; row++) {
      const reach = (row - 40) / 23;
      const sway = Math.round(Math.sin(phase - reach * 4 + index * 1.7)
        * amplitude * reach);
      ctx.drawImage(sprite, left, row, right - left, 1, x + left + sway, y + row, right - left, 1);
    }
  }
}

export function drawBlink(
  ctx: CanvasRenderingContext2D, sprite: HTMLImageElement,
  x: number, y: number, height: number,
) {
  if (height >= eye.h) return;
  const left = x + eye.x;
  const top = y + eye.y;
  ctx.fillStyle = '#290e2e';
  ctx.fillRect(left + 1, top, eye.w - 2, eye.h);
  ctx.fillRect(left, top + 1, eye.w, eye.h - 2);
  const lidY = top + Math.floor((eye.h - height) / 2);
  if (height === 1) {
    ctx.fillStyle = '#a3aa3d';
    ctx.fillRect(left + 1, lidY, eye.w - 2, 1);
  } else {
    ctx.drawImage(sprite, eye.x, eye.y, eye.w, eye.h, left, lidY, eye.w, height);
  }
}

// The pupil's dark block and the catchlight above it, inside the eye.
const pupil = { x: 29, y: 26, w: 4, h: 3 };
const catchlight = { x: 31, y: 24, w: 2, h: 2 };
export const gazeReach = 2;

// Moves the pupil by whole sprite pixels. Offsets stay within gazeReach so the
// pupil never crosses the rim. Draw this before drawBlink.
export function drawGaze(
  ctx: CanvasRenderingContext2D, sprite: HTMLImageElement,
  x: number, y: number, dx: number, dy: number,
) {
  if (!dx && !dy) return;
  ctx.fillStyle = '#c9f502';
  ctx.fillRect(x + pupil.x, y + pupil.y, pupil.w, pupil.h);
  ctx.drawImage(sprite, pupil.x, pupil.y, pupil.w, pupil.h,
    x + pupil.x + dx, y + pupil.y + dy, pupil.w, pupil.h);
  ctx.drawImage(sprite, catchlight.x, catchlight.y, catchlight.w, catchlight.h,
    x + catchlight.x, y + catchlight.y, catchlight.w, catchlight.h);
}
