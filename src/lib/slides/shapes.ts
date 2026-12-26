import type { Obj } from './types';

/** Outlines of preset shapes in points. Formulas follow the preset definitions of OOXML. */

export interface Outline {
  d: string;
  /** Lines and brackets have no inside. */
  open?: boolean;
}

type Point = [number, number];
const n = (v: number) => Math.round(v * 100) / 100;
const poly = (points: Point[]) => `M${points.map(([x, y]) => `${n(x)},${n(y)}`).join('L')}Z`;
const ellipse = (x: number, y: number, rx: number, ry: number, back = false) => {
  const sweep = back ? 0 : 1;
  return `M${n(x - rx)},${n(y)}A${n(rx)},${n(ry)} 0 1 ${sweep} ${n(x + rx)},${n(y)}A${n(rx)},${n(ry)} 0 1 ${sweep} ${n(x - rx)},${n(y)}Z`;
};

function rounded(w: number, h: number, [a, b, c, d]: number[]): string {
  const arc = (r: number, x: number, y: number) => (r ? `A${n(r)},${n(r)} 0 0 1 ${n(x)},${n(y)}` : '');
  return (
    `M${n(a)},0L${n(w - b)},0${arc(b, w, b)}L${n(w)},${n(h - c)}${arc(c, w - c, h)}` +
    `L${n(d)},${n(h)}${arc(d, 0, h - d)}L0,${n(a)}${arc(a, a, 0)}Z`
  );
}

/** Angles in degrees, clockwise from the right, on the circle before it is stretched. */
function arc(w: number, h: number, start: number, end: number, scale = 1): { d: string; from: Point } {
  const at = (deg: number): Point => {
    const t = (deg * Math.PI) / 180;
    // The definition measures angles on the ellipse itself.
    const r = 1 / Math.hypot(Math.cos(t) / (w / 2), Math.sin(t) / (h / 2));
    return [w / 2 + r * scale * Math.cos(t), h / 2 + r * scale * Math.sin(t)];
  };
  const sweep = (((end - start) % 360) + 360) % 360 || 360;
  const [from, middle, to] = [at(start), at(start + sweep / 2), at(start + sweep)];
  const half = `A${n((w / 2) * scale)},${n((h / 2) * scale)} 0 0 1 `;
  return { d: `${half}${n(middle[0])},${n(middle[1])}${half}${n(to[0])},${n(to[1])}`, from };
}

function star(w: number, h: number, points: number, inner: number, sx = 1, sy = 1): string {
  const [rx, ry] = [(w / 2) * sx, (h / 2) * sy];
  const cy = (h / 2) * sy;
  return poly(
    Array.from({ length: points * 2 }, (_, i): Point => {
      const t = -Math.PI / 2 + (i * Math.PI) / points;
      const k = i % 2 ? inner : 1;
      return [w / 2 + rx * k * Math.cos(t), cy + ry * k * Math.sin(t)];
    }),
  );
}

/** Clouds are drawn on a grid of 43200 units, from arcs. */
const CLOUD: [rx: number, ry: number, start: number, sweep: number][] = [
  [6753, 9190, -11429249, 7426832],
  [5333, 7265, -8646143, 5396714],
  [4365, 5945, -8748475, 5983381],
  [4857, 6595, -7859164, 7034504],
  [5333, 7273, -4722533, 6541615],
  [6775, 9220, -2776035, 7816140],
  [5785, 7867, 37501, 6842000],
  [6752, 9215, 1347096, 6910353],
  [7720, 10543, 3974558, 4542661],
  [4360, 5918, -16496525, 8804134],
  [4345, 5945, -14809710, 9151131],
];
function cloud(w: number, h: number): string {
  let [x, y] = [3900, 14370];
  const [kx, ky] = [w / 43200, h / 43200];
  let d = `M${n(x * kx)},${n(y * ky)}`;
  for (const [rx, ry, start, sweep] of CLOUD) {
    const a = (start / 60000) * (Math.PI / 180);
    const b = a + (sweep / 60000) * (Math.PI / 180);
    // Angles are of the ellipse, so they are turned into its parameter first.
    const t = (v: number) => Math.atan2(rx * Math.sin(v), ry * Math.cos(v));
    const [ta, tb] = [t(a), t(b)];
    x += rx * (Math.cos(tb) - Math.cos(ta));
    y += ry * (Math.sin(tb) - Math.sin(ta));
    d += `A${n(rx * kx)},${n(ry * ky)} 0 ${sweep > 10_800_000 ? 1 : 0} 1 ${n(x * kx)},${n(y * ky)}`;
  }
  return d + 'Z';
}

function callout(w: number, h: number, a: number[], radius: number): string {
  const [dx, dy] = [(w * a[0]) / 1e5, (h * a[1]) / 1e5];
  const tip: Point = [w / 2 + dx, h / 2 + dy];
  const upright = Math.abs(dy) * w > Math.abs(dx) * h;
  const base = (length: number, positive: boolean): Point =>
    positive ? [(length * 7) / 12, (length * 10) / 12] : [(length * 2) / 12, (length * 5) / 12];
  const [x1, x2] = base(w, dx > 0);
  const [y1, y2] = base(h, dy > 0);
  const r = radius;
  const turn = (x: number, y: number) => (r ? `A${n(r)},${n(r)} 0 0 1 ${n(x)},${n(y)}` : '');
  const tail = (from: string, to: string) => `L${from}L${n(tip[0])},${n(tip[1])}L${to}`;
  const top = upright && dy <= 0 ? tail(`${n(x1)},0`, `${n(x2)},0`) : '';
  const right = !upright && dx > 0 ? tail(`${n(w)},${n(y1)}`, `${n(w)},${n(y2)}`) : '';
  const bottom = upright && dy > 0 ? tail(`${n(x2)},${n(h)}`, `${n(x1)},${n(h)}`) : '';
  const left = !upright && dx <= 0 ? tail(`0,${n(y2)}`, `0,${n(y1)}`) : '';
  return (
    `M${n(r)},0${top}L${n(w - r)},0${turn(w, r)}${right}L${n(w)},${n(h - r)}${turn(w - r, h)}` +
    `${bottom}L${n(r)},${n(h)}${turn(0, h - r)}${left}L0,${n(r)}${turn(r, 0)}Z`
  );
}

const DEFAULTS: Record<string, number[]> = {
  roundRect: [16667],
  triangle: [50000],
  parallelogram: [25000],
  trapezoid: [25000],
  hexagon: [25000],
  octagon: [29289],
  plus: [25000],
  star4: [12500],
  star5: [19098],
  star6: [28868],
  star8: [37500],
  star12: [37500],
  rightArrow: [50000, 50000],
  leftArrow: [50000, 50000],
  upArrow: [50000, 50000],
  downArrow: [50000, 50000],
  leftRightArrow: [50000, 50000],
  upDownArrow: [50000, 50000],
  chevron: [50000],
  homePlate: [50000],
  wedgeRectCallout: [-20833, 62500],
  wedgeRoundRectCallout: [-20833, 62500, 16667],
  wedgeEllipseCallout: [-20833, 62500],
  donut: [25000],
  frame: [12500],
  can: [25000],
  round1Rect: [16667],
  round2SameRect: [16667, 0],
  round2DiagRect: [16667, 0],
  snip1Rect: [16667],
  bentConnector3: [50000],
  curvedConnector3: [50000],
  leftBracket: [8333],
  rightBracket: [8333],
  leftBrace: [8333, 50000],
  rightBrace: [8333, 50000],
  arc: [16200000, 0],
  pie: [0, 16200000],
  chord: [2700000, 16200000],
  blockArc: [10800000, 0, 25000],
};

export const LINES = new Set([
  'line',
  'straightConnector1',
  'bentConnector2',
  'bentConnector3',
  'curvedConnector2',
  'curvedConnector3',
]);
/** Straight lines are edited by their ends. */
export const isLine = (o: Obj) => (o.shape === 'line' || o.shape === 'straightConnector1') && !o.rotation;

export function outlines(object: Pick<Obj, 'shape' | 'adjust' | 'w' | 'h' | 'path'>): Outline[] {
  const { shape, w, h, path } = object;
  if (path) return [{ d: scalePath(path.d, w / (path.w || 1), h / (path.h || 1)) }];
  const a = (DEFAULTS[shape] ?? []).map((v, i) => object.adjust?.[i] ?? v);
  const ss = Math.min(w, h);
  const k = (i: number, max = 1) => ss * Math.min(Math.max(a[i] / 1e5, 0), max);
  const deg = (i: number) => a[i] / 60000;
  const closed = (d: string): Outline[] => [{ d }];
  const open = (d: string): Outline[] => [{ d, open: true }];
  const along = (l: number) => Math.min(k(1, 10), l);

  switch (shape) {
    case 'ellipse':
    case 'flowChartConnector':
      return closed(ellipse(w / 2, h / 2, w / 2, h / 2));
    case 'roundRect': {
      const r = k(0, 0.5);
      return closed(rounded(w, h, [r, r, r, r]));
    }
    case 'flowChartAlternateProcess':
      return closed(rounded(w, h, Array(4).fill(ss / 6)));
    case 'flowChartTerminator':
      return closed(rounded(w, h, Array(4).fill(ss / 2)));
    case 'round1Rect':
      return closed(rounded(w, h, [0, k(0, 0.5), 0, 0]));
    case 'round2SameRect':
      return closed(rounded(w, h, [k(0, 0.5), k(0, 0.5), k(1, 0.5), k(1, 0.5)]));
    case 'round2DiagRect':
      return closed(rounded(w, h, [k(0, 0.5), k(1, 0.5), k(0, 0.5), k(1, 0.5)]));
    case 'snip1Rect': {
      const s = k(0, 0.5);
      return closed(
        poly([
          [0, 0],
          [w - s, 0],
          [w, s],
          [w, h],
          [0, h],
        ]),
      );
    }
    case 'triangle':
    case 'flowChartExtract':
      return closed(
        poly([
          [0, h],
          [(w * (a[0] ?? 50000)) / 1e5, 0],
          [w, h],
        ]),
      );
    case 'rtTriangle':
      return closed(
        poly([
          [0, 0],
          [w, h],
          [0, h],
        ]),
      );
    case 'diamond':
    case 'flowChartDecision':
      return closed(
        poly([
          [w / 2, 0],
          [w, h / 2],
          [w / 2, h],
          [0, h / 2],
        ]),
      );
    case 'parallelogram':
    case 'flowChartInputOutput': {
      const s = shape === 'parallelogram' ? Math.min(k(0, 100), w) : w / 5;
      return closed(
        poly([
          [s, 0],
          [w, 0],
          [w - s, h],
          [0, h],
        ]),
      );
    }
    case 'trapezoid': {
      const s = Math.min(k(0, 100), w / 2);
      return closed(
        poly([
          [s, 0],
          [w - s, 0],
          [w, h],
          [0, h],
        ]),
      );
    }
    case 'pentagon':
      return closed(poly(regular(w, h, 1.05146, 1.10557)));
    case 'hexagon': {
      const s = Math.min(k(0, 100), w / 2);
      return closed(
        poly([
          [0, h / 2],
          [s, 0],
          [w - s, 0],
          [w, h / 2],
          [w - s, h],
          [s, h],
        ]),
      );
    }
    case 'octagon': {
      const s = k(0, 0.5);
      return closed(
        poly([
          [s, 0],
          [w - s, 0],
          [w, s],
          [w, h - s],
          [w - s, h],
          [s, h],
          [0, h - s],
          [0, s],
        ]),
      );
    }
    case 'plus':
    case 'mathPlus': {
      const s = shape === 'plus' ? k(0, 0.5) : ss * 0.38;
      return closed(
        poly([
          [s, 0],
          [w - s, 0],
          [w - s, s],
          [w, s],
          [w, h - s],
          [w - s, h - s],
          [w - s, h],
          [s, h],
          [s, h - s],
          [0, h - s],
          [0, s],
          [s, s],
        ]),
      );
    }
    case 'star4':
    case 'star8':
    case 'star12':
      return closed(star(w, h, Number(shape.slice(4)), a[0] / 50000));
    case 'star5':
      return closed(star(w, h, 5, a[0] / 50000, 1.05146, 1.10557));
    case 'star6':
      return closed(star(w, h, 6, a[0] / 50000, 1.1547));
    case 'rightArrow':
    case 'leftArrow':
    case 'upArrow':
    case 'downArrow': {
      const upright = shape === 'upArrow' || shape === 'downArrow';
      const [length, across] = upright ? [h, w] : [w, h];
      const head = along(length);
      const s = (across * (1 - Math.min(a[0] / 1e5, 1))) / 2;
      const points: Point[] = [
        [0, s],
        [length - head, s],
        [length - head, 0],
        [length, across / 2],
        [length - head, across],
        [length - head, across - s],
        [0, across - s],
      ];
      const back = shape === 'leftArrow' || shape === 'upArrow';
      return closed(
        poly(
          points.map(([p, q]): Point => {
            const along = back ? length - p : p;
            return upright ? [q, along] : [along, q];
          }),
        ),
      );
    }
    case 'leftRightArrow':
    case 'upDownArrow': {
      const upright = shape === 'upDownArrow';
      const [length, across] = upright ? [h, w] : [w, h];
      const head = Math.min(along(length), length / 2);
      const s = (across * (1 - Math.min(a[0] / 1e5, 1))) / 2;
      const points: Point[] = [
        [0, across / 2],
        [head, 0],
        [head, s],
        [length - head, s],
        [length - head, 0],
        [length, across / 2],
        [length - head, across],
        [length - head, across - s],
        [head, across - s],
        [head, across],
      ];
      return closed(poly(points.map(([p, q]): Point => (upright ? [q, p] : [p, q]))));
    }
    case 'chevron': {
      const s = Math.min(k(0, 100), w);
      return closed(
        poly([
          [0, 0],
          [w - s, 0],
          [w, h / 2],
          [w - s, h],
          [0, h],
          [s, h / 2],
        ]),
      );
    }
    case 'homePlate': {
      const s = Math.min(k(0, 100), w);
      return closed(
        poly([
          [0, 0],
          [w - s, 0],
          [w, h / 2],
          [w - s, h],
          [0, h],
        ]),
      );
    }
    case 'wedgeRectCallout':
      return closed(callout(w, h, a, 0));
    case 'wedgeRoundRectCallout':
      return closed(callout(w, h, a, k(2, 0.5)));
    case 'wedgeEllipseCallout': {
      const tip: Point = [w / 2 + (w * a[0]) / 1e5, h / 2 + (h * a[1]) / 1e5];
      const at = (Math.atan2((tip[1] - h / 2) * w, (tip[0] - w / 2) * h) * 180) / Math.PI;
      const point = (angle: number): Point => {
        const t = (angle * Math.PI) / 180;
        return [w / 2 + (w / 2) * Math.cos(t), h / 2 + (h / 2) * Math.sin(t)];
      };
      const [from, to] = [point(at + 11), point(at - 11)];
      return closed(
        `M${n(tip[0])},${n(tip[1])}L${n(from[0])},${n(from[1])}A${n(w / 2)},${n(h / 2)} 0 1 1 ${n(to[0])},${n(to[1])}Z`,
      );
    }
    case 'cloud':
      return closed(cloud(w, h));
    case 'donut': {
      const s = k(0, 0.5);
      return closed(ellipse(w / 2, h / 2, w / 2, h / 2) + ellipse(w / 2, h / 2, w / 2 - s, h / 2 - s, true));
    }
    case 'frame': {
      const s = k(0, 0.5);
      return closed(
        `M0,0L${n(w)},0L${n(w)},${n(h)}L0,${n(h)}ZM${n(s)},${n(s)}L${n(s)},${n(h - s)}L${n(w - s)},${n(h - s)}L${n(w - s)},${n(s)}Z`,
      );
    }
    case 'heart': {
      const [x1, x2, x3, x4] = [
        w / 2 - (w * 49) / 48,
        w / 2 - (w * 10) / 48,
        w / 2 + (w * 10) / 48,
        w / 2 + (w * 49) / 48,
      ];
      return closed(
        `M${n(w / 2)},${n(h / 4)}C${n(x3)},${n(-h / 3)} ${n(x4)},${n(h / 4)} ${n(w / 2)},${n(h)}` +
          `C${n(x1)},${n(h / 4)} ${n(x2)},${n(-h / 3)} ${n(w / 2)},${n(h / 4)}Z`,
      );
    }
    case 'can': {
      const r = k(0, 0.5) / 2;
      const top = `A${n(w / 2)},${n(r)} 0 0 1 ${n(w)},${n(r)}`;
      return [
        {
          d: `M0,${n(r)}${top}L${n(w)},${n(h - r)}A${n(w / 2)},${n(r)} 0 0 1 0,${n(h - r)}Z`,
        },
        { d: `M0,${n(r)}A${n(w / 2)},${n(r)} 0 0 0 ${n(w)},${n(r)}`, open: true },
      ];
    }
    case 'arc': {
      const { d, from } = arc(w, h, deg(0), deg(1));
      return open(`M${n(from[0])},${n(from[1])}${d}`);
    }
    case 'pie':
    case 'chord': {
      const { d, from } = arc(w, h, deg(0), deg(1));
      const centre = shape === 'pie' ? `L${n(w / 2)},${n(h / 2)}` : '';
      return closed(`M${n(from[0])},${n(from[1])}${d}${centre}Z`);
    }
    case 'blockArc': {
      const { d, from } = arc(w, h, deg(0), deg(1));
      const thick = Math.min(a[2] / 1e5, 0.5) * ss;
      const [rx, ry] = [w / 2 - thick, h / 2 - thick];
      const at = (angle: number): Point => {
        const t = (angle * Math.PI) / 180;
        return [w / 2 + rx * Math.cos(t), h / 2 + ry * Math.sin(t)];
      };
      const [end, start] = [at(deg(1)), at(deg(0))];
      const sweep = (((deg(1) - deg(0)) % 360) + 360) % 360;
      return closed(
        `M${n(from[0])},${n(from[1])}${d}L${n(end[0])},${n(end[1])}` +
          `A${n(rx)},${n(ry)} 0 ${sweep > 180 ? 1 : 0} 0 ${n(start[0])},${n(start[1])}Z`,
      );
    }
    case 'leftBracket':
    case 'rightBracket': {
      const r = Math.min(k(0, 100), h / 2);
      return open(
        shape === 'leftBracket'
          ? `M${n(w)},0A${n(w)},${n(r)} 0 0 0 0,${n(r)}L0,${n(h - r)}A${n(w)},${n(r)} 0 0 0 ${n(w)},${n(h)}`
          : `M0,0A${n(w)},${n(r)} 0 0 1 ${n(w)},${n(r)}L${n(w)},${n(h - r)}A${n(w)},${n(r)} 0 0 1 0,${n(h)}`,
      );
    }
    case 'leftBrace':
    case 'rightBrace': {
      const r = Math.min(k(0, 100), h / 4);
      const y = Math.min(Math.max((h * a[1]) / 1e5, 2 * r), h - 2 * r);
      const flip = (x: number) => n(shape === 'leftBrace' ? x : w - x);
      const s = shape === 'leftBrace' ? 0 : 1;
      const bend = (sweep: number, x: number, to: number) =>
        `A${n(w / 2)},${n(r)} 0 0 ${sweep} ${flip(x)},${n(to)}`;
      return open(
        `M${flip(w)},0${bend(s, w / 2, r)}L${flip(w / 2)},${n(y - r)}${bend(1 - s, 0, y)}` +
          `${bend(1 - s, w / 2, y + r)}L${flip(w / 2)},${n(h - r)}${bend(s, w, h)}`,
      );
    }
    case 'line':
    case 'straightConnector1':
      return open(`M0,0L${n(w)},${n(h)}`);
    case 'bentConnector2':
      return open(`M0,0L${n(w)},0L${n(w)},${n(h)}`);
    case 'bentConnector3': {
      const x = n((w * a[0]) / 1e5);
      return open(`M0,0L${x},0L${x},${n(h)}L${n(w)},${n(h)}`);
    }
    case 'curvedConnector2':
      return open(`M0,0C${n(w / 2)},0 ${n(w)},${n(h / 2)} ${n(w)},${n(h)}`);
    case 'curvedConnector3': {
      const x = (w * a[0]) / 1e5;
      return open(
        `M0,0C${n(x / 2)},0 ${n(x)},${n(h / 4)} ${n(x)},${n(h / 2)}` +
          `C${n(x)},${n((h * 3) / 4)} ${n((x + w) / 2)},${n(h)} ${n(w)},${n(h)}`,
      );
    }
    default:
      return closed(`M0,0L${n(w)},0L${n(w)},${n(h)}L0,${n(h)}Z`);
  }
}

function regular(w: number, h: number, hf: number, vf: number): Point[] {
  const [rx, ry, cy] = [(w / 2) * hf, (h / 2) * vf, (h / 2) * vf];
  return Array.from({ length: 5 }, (_, i): Point => {
    const t = -Math.PI / 2 + (i * 2 * Math.PI) / 5;
    return [w / 2 + rx * Math.cos(t), cy + ry * Math.sin(t)];
  });
}

/** Stretches a path to a size. Stretching with a transform would distort its line. */
export function scalePath(d: string, sx: number, sy: number): string {
  return d.replace(/([MLCQAZ])([^MLCQAZ]*)/g, (_, command: string, rest: string) => {
    const v = rest.match(/-?[\d.]+(?:e-?\d+)?/g)?.map(Number) ?? [];
    if (command === 'A') {
      const out: number[] = [];
      for (let i = 0; i + 6 < v.length; i += 7) {
        out.push(v[i] * sx, v[i + 1] * sy, v[i + 2], v[i + 3], v[i + 4], v[i + 5] * sx, v[i + 6] * sy);
      }
      return command + out.map(n).join(' ');
    }
    return command + v.map((p, i) => n(p * (i % 2 ? sy : sx))).join(' ');
  });
}

/** The part of a shape that text may use, as fractions of its size. */
export function textArea(object: Obj): [left: number, top: number, right: number, bottom: number] {
  const { shape, w, h } = object;
  const ss = Math.min(w, h);
  const a = (i: number) => object.adjust?.[i] ?? DEFAULTS[shape]?.[i] ?? 0;
  const even = (x: number, y: number): [number, number, number, number] => [x, y, x, y];
  switch (shape) {
    case 'ellipse':
    case 'flowChartConnector':
    case 'wedgeEllipseCallout':
    case 'donut':
      return even(0.1464, 0.1464);
    case 'cloud':
      return [0.07, 0.15, 0.2, 0.2];
    case 'roundRect': {
      const r = (ss * Math.min(a(0) / 1e5, 0.5) * 0.29289) / 1;
      return even(r / w, r / h);
    }
    case 'triangle':
      return [0.25, 0.5, 0.25, 0];
    case 'rtTriangle':
      return [0.0833, 0.5833, 0.4167, 0.0833];
    case 'diamond':
    case 'flowChartDecision':
      return even(0.25, 0.25);
    case 'parallelogram':
    case 'trapezoid':
    case 'hexagon':
      return even(Math.min(0.2, (ss * a(0)) / 1e5 / w / 1.5), 0.1);
    case 'octagon':
      return even((ss * a(0)) / 2e5 / w, (ss * a(0)) / 2e5 / h);
    case 'pentagon':
      return [0.15, 0.2, 0.15, 0];
    case 'star5':
      return [0.31, 0.38, 0.31, 0.24];
    case 'star4':
    case 'star6':
    case 'star8':
    case 'star12':
      return even(0.25, 0.25);
    case 'heart':
      return [0.1667, 0.25, 0.1667, 0.3333];
    case 'rightArrow':
    case 'leftArrow':
    case 'leftRightArrow':
      return even(0, (1 - a(0) / 1e5) / 2);
    case 'upArrow':
    case 'downArrow':
    case 'upDownArrow':
      return even((1 - a(0) / 1e5) / 2, 0);
    case 'chevron': {
      const s = Math.min(0.45, (ss * a(0)) / 1e5 / w);
      return even(s, 0);
    }
    case 'homePlate':
      return [0, 0, Math.min(0.45, (ss * a(0)) / 2e5 / w), 0];
    case 'can':
      return [0, (ss * a(0)) / 1e5 / h, 0, 0];
    default:
      return even(0, 0);
  }
}

export const GALLERY: { label: string; shapes: [shape: string, name: string][] }[] = [
  {
    label: 'Lines',
    shapes: [
      ['line', 'Line'],
      ['arrow', 'Arrow'],
      ['doubleArrow', 'Double arrow'],
    ],
  },
  {
    label: 'Basic',
    shapes: [
      ['rect', 'Rectangle'],
      ['roundRect', 'Rounded rectangle'],
      ['ellipse', 'Ellipse'],
      ['triangle', 'Triangle'],
      ['rtTriangle', 'Right triangle'],
      ['diamond', 'Diamond'],
      ['parallelogram', 'Parallelogram'],
      ['trapezoid', 'Trapezoid'],
      ['pentagon', 'Pentagon'],
      ['hexagon', 'Hexagon'],
      ['octagon', 'Octagon'],
      ['plus', 'Cross'],
      ['donut', 'Ring'],
      ['frame', 'Frame'],
      ['can', 'Cylinder'],
      ['heart', 'Heart'],
      ['cloud', 'Cloud'],
      ['star5', 'Star'],
    ],
  },
  {
    label: 'Arrows',
    shapes: [
      ['rightArrow', 'Right arrow'],
      ['leftArrow', 'Left arrow'],
      ['upArrow', 'Up arrow'],
      ['downArrow', 'Down arrow'],
      ['leftRightArrow', 'Left and right arrow'],
      ['chevron', 'Chevron'],
      ['homePlate', 'Arrow box'],
    ],
  },
  {
    label: 'Speech',
    shapes: [
      ['wedgeRectCallout', 'Speech box'],
      ['wedgeRoundRectCallout', 'Rounded speech box'],
      ['wedgeEllipseCallout', 'Speech bubble'],
    ],
  },
];
