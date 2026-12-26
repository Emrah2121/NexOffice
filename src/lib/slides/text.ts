import { css } from './color';
import { textArea } from './shapes';
import type {
  Level,
  Look,
  Obj,
  ParaProps,
  Paragraph,
  Run,
  RunProps,
  Spacing,
  TextBody,
  Theme,
} from './types';

/** How text looks: the same rules draw slides, measure text and dress the text being edited. */

export const RUN_KEYS = [
  'size',
  'bold',
  'italic',
  'underline',
  'strike',
  'caps',
  'color',
  'font',
  'shift',
  'tracking',
] as const satisfies (keyof RunProps)[];
export const PARA_KEYS = [
  'align',
  'margin',
  'indent',
  'line',
  'before',
  'after',
  'bullet',
  'bulletColor',
  'bulletFont',
  'bulletSize',
] as const satisfies (keyof ParaProps)[];

export function pick<T extends object, K extends keyof T>(from: T, keys: readonly K[]): Pick<T, K> {
  const out = {} as Pick<T, K>;
  for (const key of keys) if (from[key] !== undefined && from[key] !== null) out[key] = from[key];
  return out;
}

/** `top` over `base`, where missing values let the base through. */
export const over = <T extends object>(top: T, base: T, keys: readonly (keyof T)[]): T =>
  ({ ...base, ...pick(top, keys) }) as T;

export const levelOf = (style: Level[] | undefined, level: number): Level =>
  style?.[Math.min(level, 8)] ?? { para: {}, run: {} };

export function fontName(font: string | undefined, theme: Theme): string {
  if (!font) return theme.minor;
  if (font.startsWith('+')) return font.startsWith('+mj') ? theme.major : theme.minor;
  return font;
}

const family = (font: string, theme: Theme) =>
  `"${fontName(font, theme).replace(/["\\;]/g, '')}","Segoe UI",sans-serif`;

const ratios = new Map<string, number>();
let pen: CanvasRenderingContext2D | null | undefined;
/** Height of a single line, relative to the font size. */
function lineRatio(font: string, theme: Theme): number {
  const name = family(font, theme);
  let ratio = ratios.get(name);
  if (ratio === undefined) {
    pen ??= typeof OffscreenCanvas === 'undefined' ? null : document.createElement('canvas').getContext('2d');
    ratio = 1.2;
    if (pen) {
      pen.font = `100px ${name}`;
      const m = pen.measureText('x');
      ratio = (m.fontBoundingBoxAscent + m.fontBoundingBoxDescent) / 100 || 1.2;
    }
    ratios.set(name, ratio);
  }
  return ratio;
}

const space = (value: Spacing | undefined) =>
  !value ? '0' : 'lines' in value ? `${value.lines * 1.2}em` : `calc(var(--s) * ${value.points}px)`;

/** Everything a paragraph shows without formatting of its own runs. */
export function paragraphCss(p: Paragraph, style: Level[], theme: Theme): string {
  const level = levelOf(style, p.level);
  const para = over<ParaProps>(p, level.para, PARA_KEYS);
  // An empty paragraph is as tall as the text that will be typed into it.
  const run = p.runs.length ? level.run : over<RunProps>(p.end ?? {}, level.run, RUN_KEYS);
  const line = para.line ?? { lines: 1 };
  const font = run.font ?? '+mn-lt';
  return [
    `font-family:${family(font, theme)}`,
    `font-size:calc(var(--s) * ${run.size ?? 18}px)`,
    `color:${css(run.color ?? 'dk1', theme)}`,
    `font-weight:${run.bold ? 700 : 400}`,
    `font-style:${run.italic ? 'italic' : 'normal'}`,
    run.underline ? 'text-decoration:underline' : '',
    run.caps ? 'text-transform:uppercase' : '',
    `letter-spacing:calc(var(--s) * ${run.tracking ?? 0}px)`,
    'lines' in line
      ? `--lh:calc(var(--t) * ${line.lines});line-height:calc(var(--lh) * ${lineRatio(font, theme)})`
      : `--lh:initial;line-height:${line.points}px`,
    `text-align:${para.align ?? 'left'}`,
    `padding-left:${para.margin ?? 0}px`,
    `text-indent:${para.indent ?? 0}px`,
    `margin:${space(para.before)} 0 ${space(para.after)}`,
  ]
    .filter(Boolean)
    .join(';');
}

/** Only what is set on the run itself. The rest is inherited from the paragraph. */
export function runCss(run: RunProps & { link?: string }, theme: Theme): string {
  const out: string[] = [];
  const small = run.shift ? 0.66 : 1;
  if (run.size) out.push(`font-size:calc(var(--s) * ${run.size * small}px)`);
  else if (run.shift) out.push('font-size:.66em');
  if (run.shift) out.push(`vertical-align:${run.shift * 1.4}em;line-height:0`);
  if (run.bold !== undefined) out.push(`font-weight:${run.bold ? 700 : 400}`);
  if (run.italic !== undefined) out.push(`font-style:${run.italic ? 'italic' : 'normal'}`);
  const lines = [(run.underline || run.link) && 'underline', run.strike && 'line-through'].filter(Boolean);
  if (lines.length) out.push(`text-decoration:${lines.join(' ')}`);
  if (run.caps !== undefined) out.push(`text-transform:${run.caps ? 'uppercase' : 'none'}`);
  if (run.tracking !== undefined) out.push(`letter-spacing:calc(var(--s) * ${run.tracking}px)`);
  if (run.link) out.push(`color:${css('hlink', theme)}`);
  else if (run.color) out.push(`color:${css(run.color, theme)}`);
  if (run.font) {
    out.push(`font-family:${family(run.font, theme)}`);
    if (!run.shift) out.push(`line-height:calc(var(--lh) * ${lineRatio(run.font, theme)})`);
  }
  return out.join(';');
}

const roman = (value: number) => {
  const table: [number, string][] = [
    [1000, 'm'],
    [900, 'cm'],
    [500, 'd'],
    [400, 'cd'],
    [100, 'c'],
    [90, 'xc'],
    [50, 'l'],
    [40, 'xl'],
    [10, 'x'],
    [9, 'ix'],
    [5, 'v'],
    [4, 'iv'],
    [1, 'i'],
  ];
  let out = '';
  for (const [size, sign] of table) while (value >= size) [out, value] = [out + sign, value - size];
  return out;
};

export function numberText(style: string, value: number): string {
  const kind = /^(arabic|alphaLc|alphaUc|romanLc|romanUc)/.exec(style)?.[1] ?? 'arabic';
  const letter = () => String.fromCharCode(97 + ((value - 1) % 26)).repeat(Math.ceil(value / 26));
  const plain = kind.startsWith('alpha') ? letter() : kind.startsWith('roman') ? roman(value) : String(value);
  const text = kind.endsWith('Uc') ? plain.toUpperCase() : plain;
  if (style.endsWith('ParenBoth')) return `(${text})`;
  if (style.endsWith('ParenR')) return `${text})`;
  return style.endsWith('Plain') ? text : `${text}.`;
}

/** Symbol fonts put pictures on letters. These are the same signs in Unicode. */
const SYMBOLS: Record<string, string> = {
  '§': '▪',
  Ø: '➢',
  ü: '✓',
  û: '✗',
  q: '❑',
  v: '❖',
  l: '●',
  n: '■',
  '·': '•',
  à: '→',
  è: '➔',
  o: '□',
  '¨': '□',
};

export interface Marker {
  text: string;
  css: string;
}

export function markers(paragraphs: Paragraph[], style: Level[], theme: Theme): (Marker | null)[] {
  const counters: ({ style: string; value: number } | undefined)[] = [];
  return paragraphs.map((p) => {
    const level = levelOf(style, p.level);
    const para = over<ParaProps>(p, level.para, PARA_KEYS);
    const bullet = para.bullet;
    if (!p.runs.some((r) => r.text)) return null;
    counters.length = Math.min(counters.length, p.level + 1);
    if (!bullet || bullet.kind === 'none') {
      counters[p.level] = undefined;
      return null;
    }
    const run = over<RunProps>(p.runs[0], level.run, RUN_KEYS);
    let text: string;
    let font = para.bulletFont;
    if (bullet.kind === 'number') {
      const last = counters[p.level];
      const value = last?.style === bullet.style ? last.value + 1 : bullet.start;
      counters[p.level] = { style: bullet.style, value };
      text = numberText(bullet.style, value);
      font = undefined;
    } else {
      counters[p.level] = undefined;
      text = bullet.text;
      if (/^(wingdings|symbol|webdings)/i.test(font ?? '')) {
        text = SYMBOLS[text] ?? '•';
        font = undefined;
      }
    }
    const width = Math.max(0, -(para.indent ?? 0));
    return {
      text,
      css: [
        `--mw:${width}px`,
        `--mc:${css(para.bulletColor ?? run.color ?? 'dk1', theme)}`,
        `--ms:calc(var(--s) * ${(run.size ?? 18) * (para.bulletSize ?? 1)}px)`,
        `--mf:${font ? family(font, theme) : 'inherit'}`,
      ].join(';'),
    };
  });
}

export const hasText = (body: TextBody | undefined) =>
  Boolean(body?.paragraphs.some((p) => p.runs.some((r) => r.text)));

export const plainText = (body: TextBody | undefined) =>
  body?.paragraphs.map((p) => p.runs.map((r) => r.text).join('')).join('\n') ?? '';

/** Builds the paragraphs for showing, printing and measuring. */
export function renderText(body: TextBody, style: Level[], look: Look): HTMLElement[] {
  const marks = markers(body.paragraphs, style, look.theme);
  return body.paragraphs.map((p, i) => {
    const element = document.createElement('p');
    const marker = marks[i];
    element.style.cssText = paragraphCss(p, style, look.theme) + (marker ? `;${marker.css}` : '');
    if (marker) element.dataset.marker = marker.text;
    for (const run of p.runs) {
      const span = document.createElement(run.link ? 'a' : 'span');
      span.style.cssText = runCss(run, look.theme);
      if (run.link) (span as HTMLAnchorElement).href = run.link;
      span.textContent = run.field === 'slidenum' ? String(look.number) : run.text;
      element.append(span);
    }
    // A line break at the end needs something after it to take up a line.
    if (!p.runs.length || p.runs.at(-1)?.text.endsWith('\n')) element.append(document.createElement('br'));
    return element;
  });
}

const STEPS: [scale: number, tighten: number][] = [
  [1, 0],
  [0.925, 0.1],
  [0.85, 0.2],
  [0.775, 0.2],
  [0.7, 0.2],
  [0.625, 0.2],
  [0.55, 0.2],
  [0.475, 0.2],
  [0.4, 0.2],
  [0.325, 0.2],
  [0.25, 0.2],
];

/** Shrinks text or grows the box after a change, as the box asks for. */
export function fitText(object: Obj, look: Look): Obj {
  const body = object.text;
  if (!body || body.fit === 'none' || body.turn) return object;
  const [l, t, r, b] = textArea(object);
  const [left, top, right, bottom] = body.insets;
  const room = {
    w: Math.max(1, object.w * (1 - l - r) - left - right),
    h: Math.max(1, object.h * (1 - t - b) - top - bottom),
  };
  const probe = document.createElement('div');
  probe.className = 'slide-text';
  probe.style.cssText = `position:absolute;visibility:hidden;left:0;top:0;--s:1;--t:1;${
    body.wrap ? `width:${room.w}px` : 'white-space:pre;width:max-content'
  }`;
  probe.append(...renderText(body, look.styles[object.style] ?? [], look));
  document.body.append(probe);
  try {
    if (!probe.offsetHeight) return object;
    if (body.fit === 'shrink') {
      const step =
        STEPS.find(([scale, tighten]) => {
          probe.style.setProperty('--s', String(scale));
          probe.style.setProperty('--t', String(1 - tighten));
          return probe.offsetHeight <= room.h + 1;
        }) ?? STEPS[STEPS.length - 1];
      if (step[0] === body.scale && step[1] === body.tighten) return object;
      return { ...object, text: { ...body, scale: step[0], tighten: step[1] } };
    }
    if (l + t + r + b > 0) return object;
    const next = { ...object };
    next.h = Math.ceil((probe.offsetHeight + top + bottom) * 10) / 10;
    if (body.anchor === 'middle') next.y -= (next.h - object.h) / 2;
    if (body.anchor === 'bottom') next.y -= next.h - object.h;
    if (!body.wrap) {
      next.w = Math.ceil(probe.offsetWidth + left + right + 1);
      const align = body.paragraphs[0]?.align ?? look.styles[object.style]?.[0]?.para.align;
      if (align === 'center') next.x -= (next.w - object.w) / 2;
      if (align === 'right') next.x -= next.w - object.w;
    }
    const same = Math.abs(next.h - object.h) < 0.5 && Math.abs(next.w - object.w) < 0.5;
    return same ? object : next;
  } finally {
    probe.remove();
  }
}

/** Removes empty values, so that unset and missing are the same. */
export function clean<T extends object>(value: T): T {
  const out = { ...value };
  for (const key of Object.keys(out) as (keyof T)[]) {
    if (out[key] === undefined || out[key] === null) delete out[key];
  }
  return out;
}

export type RunChange = { [K in keyof RunProps]?: RunProps[K] | null } & { link?: string | null };
export type ParaChange = { [K in keyof ParaProps]?: ParaProps[K] | null } & { level?: number };

export const changeRuns = (body: TextBody, change: RunChange): TextBody => ({
  ...body,
  paragraphs: body.paragraphs.map((p) => {
    const next = { ...p, runs: p.runs.map((r) => clean({ ...r, ...change }) as Run) };
    // Text typed later into an empty paragraph takes the formatting of its end.
    if (p.end || !p.runs.length) next.end = clean({ text: '', ...p.end, ...change, link: undefined }) as Run;
    return next;
  }),
});

export const changeParagraphs = (
  body: TextBody,
  change: (p: Omit<Paragraph, 'runs'>) => ParaChange,
): TextBody => ({
  ...body,
  paragraphs: body.paragraphs.map((p) => clean({ ...p, ...change(p) }) as Paragraph),
});

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** Writes inherited formatting into the text, for a box that will inherit something else. */
export function bake(body: TextBody, from: Level[], to: Level[], foreign: boolean): TextBody {
  const settle = <T extends object>(own: T, old: T, next: T, keys: readonly (keyof T)[]) => {
    const all = over(own, old, keys);
    const out = { ...own };
    for (const key of keys) {
      if (all[key] === undefined || same(all[key], next[key])) delete out[key];
      else out[key] = all[key];
    }
    return out;
  };
  const run = (r: Run, level: number): Run => {
    const out = settle<Run>(
      r,
      { ...levelOf(from, level).run } as Run,
      levelOf(to, level).run as Run,
      RUN_KEYS,
    );
    // The original record of another file can point at things that are only there.
    if (foreign) delete out.xml;
    return out;
  };
  return {
    ...body,
    paragraphs: body.paragraphs.map((p) => {
      const out = settle<Paragraph>(
        p,
        levelOf(from, p.level).para as Paragraph,
        levelOf(to, p.level).para as Paragraph,
        PARA_KEYS,
      );
      if (foreign) delete out.xml;
      out.runs = p.runs.map((r) => run(r, p.level));
      if (p.end || !p.runs.length) out.end = run(p.end ?? { text: '' }, p.level);
      return out;
    }),
  };
}
