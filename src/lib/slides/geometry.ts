import type { Obj } from './types';

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

const round = (v: number) => Math.round(v * 100) / 100;

/** The upright box around an object, which may be turned. */
export function bounds(o: Box & { rotation?: number }): Box {
  const t = ((o.rotation ?? 0) * Math.PI) / 180;
  if (!t) return { x: o.x, y: o.y, w: o.w, h: o.h };
  const w = Math.abs(o.w * Math.cos(t)) + Math.abs(o.h * Math.sin(t));
  const h = Math.abs(o.w * Math.sin(t)) + Math.abs(o.h * Math.cos(t));
  return { x: o.x + (o.w - w) / 2, y: o.y + (o.h - h) / 2, w, h };
}

export function union(boxes: Box[]): Box {
  const x = Math.min(...boxes.map((b) => b.x));
  const y = Math.min(...boxes.map((b) => b.y));
  return {
    x,
    y,
    w: Math.max(...boxes.map((b) => b.x + b.w)) - x,
    h: Math.max(...boxes.map((b) => b.y + b.h)) - y,
  };
}

/** Moves one side or corner. The opposite one stays where it is, also in a turned object. */
export function resize(o: Obj, side: [number, number], dx: number, dy: number, keep: boolean): Box {
  const t = (o.rotation * Math.PI) / 180;
  const [cos, sin] = [Math.cos(t), Math.sin(t)];
  const [lx, ly] = [dx * cos + dy * sin, -dx * sin + dy * cos];
  let w = Math.max(side[0] ? 4 : 0, o.w + side[0] * lx);
  let h = Math.max(side[1] ? 4 : 0, o.h + side[1] * ly);
  if (keep && side[0] && side[1] && o.w > 0 && o.h > 0) {
    const scale = Math.max(w / o.w, h / o.h);
    [w, h] = [o.w * scale, o.h * scale];
  }
  const [mx, my] = [(side[0] * (w - o.w)) / 2, (side[1] * (h - o.h)) / 2];
  const cx = o.x + o.w / 2 + mx * cos - my * sin;
  const cy = o.y + o.h / 2 + mx * sin + my * cos;
  return { x: round(cx - w / 2), y: round(cy - h / 2), w: round(w), h: round(h) };
}

/** The place of a line between two points. */
export function between(x1: number, y1: number, x2: number, y2: number) {
  return {
    x: round(Math.min(x1, x2)),
    y: round(Math.min(y1, y2)),
    w: round(Math.abs(x2 - x1)),
    h: round(Math.abs(y2 - y1)),
    flipH: x2 < x1,
    flipV: y2 < y1,
  };
}

export const ends = (o: Obj): [x1: number, y1: number, x2: number, y2: number] => [
  o.flipH ? o.x + o.w : o.x,
  o.flipV ? o.y + o.h : o.y,
  o.flipH ? o.x : o.x + o.w,
  o.flipV ? o.y : o.y + o.h,
];

export interface Snap {
  dx: number;
  dy: number;
  /** Positions of the lines to show. */
  x: number | null;
  y: number | null;
}

/** Pulls a moving box to edges and centres of other boxes. */
export function snap(moving: Box, others: Box[], reach: number): Snap {
  const nearest = (at: number, size: number, lines: number[]) => {
    let best: { shift: number; line: number } | null = null;
    for (const line of lines) {
      for (const point of [at, at + size / 2, at + size]) {
        const shift = line - point;
        if (Math.abs(shift) <= reach && (!best || Math.abs(shift) < Math.abs(best.shift) - 0.01))
          best = { shift, line };
      }
    }
    return best;
  };
  const x = nearest(
    moving.x,
    moving.w,
    others.flatMap((b) => [b.x, b.x + b.w / 2, b.x + b.w]),
  );
  const y = nearest(
    moving.y,
    moving.h,
    others.flatMap((b) => [b.y, b.y + b.h / 2, b.y + b.h]),
  );
  return { dx: x?.shift ?? 0, dy: y?.shift ?? 0, x: x?.line ?? null, y: y?.line ?? null };
}
