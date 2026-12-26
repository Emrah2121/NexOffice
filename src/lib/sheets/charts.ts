import { absoluteName, quoteSheet } from './address';
import type { Cells } from './cells';
import type { Area, ChartKind, Series, SeriesData } from './types';

/** Colours for series, in this order. Neighbours stay distinct for colour-blind readers. */
export const COLORS = [
  '#257de0',
  '#f47230',
  '#00b894',
  '#f2a600',
  '#ee7fac',
  '#008a17',
  '#6a4ce2',
  '#ec4647',
];
/** Several slices or series can only be told apart up to a point. */
const MAX_SERIES = 24;

/** Works out names, categories and values from a range, the way people lay out tables. */
export async function seriesFor(cells: Cells, sheet: string, area: Area, kind: ChartKind): Promise<Series[]> {
  const [rows, cols] = [area.r2 - area.r1 + 1, area.c2 - area.c1 + 1];
  const sample = await cells.read({
    ...area,
    r2: Math.min(area.r2, area.r1 + 60),
    c2: Math.min(area.c2, area.c1 + 60),
  });
  if (!sample.some((c) => c.a === 'r')) return [];
  const filled = sample.filter((c) => c.t !== '');
  const isText = (test: (c: (typeof filled)[number]) => boolean) => {
    const list = filled.filter(test);
    return list.length === 0 || list.every((c) => c.a === 'l');
  };
  const inBody = (c: (typeof filled)[number]) => c.r > area.r1 && c.c > area.c1;
  // Headings can be years: numbers beside an empty corner count as headings too.
  const corner = filled.some((c) => c.r === area.r1 && c.c === area.c1);
  const dated = (c: (typeof filled)[number]) => /[ymdh]/i.test(cells.styles[c.s]?.format ?? '');
  const headRow = rows > 1 && (isText((c) => c.r === area.r1 && c.c > area.c1) || (!corner && cols > 1));
  const firstColumn = filled.filter((c) => c.c === area.c1 && c.r > area.r1);
  const headCol =
    cols > 1 &&
    (isText((c) => c.c === area.c1 && c.r > area.r1) ||
      !corner ||
      (firstColumn.length > 0 && firstColumn.every(dated)) ||
      kind === 'scatter');
  const body = { ...area, r1: area.r1 + (headRow ? 1 : 0), c1: area.c1 + (headCol ? 1 : 0) };
  if (!filled.some((c) => inBody(c) || c.a === 'r')) return [];
  const ref = (a: Area) => `${quoteSheet(sheet)}!${absoluteName(a)}`;
  const byColumn = kind === 'scatter' || rows - (headRow ? 1 : 0) >= cols - (headCol ? 1 : 0);
  const count = byColumn ? body.c2 - body.c1 + 1 : body.r2 - body.r1 + 1;
  const take = kind === 'pie' ? 1 : Math.min(count, MAX_SERIES);
  return Array.from({ length: take }, (_, i) => {
    const line = byColumn
      ? { ...body, c1: body.c1 + i, c2: body.c1 + i }
      : { ...body, r1: body.r1 + i, r2: body.r1 + i };
    const name = byColumn
      ? headRow && { r1: area.r1, r2: area.r1, c1: line.c1, c2: line.c1 }
      : headCol && { r1: line.r1, r2: line.r1, c1: area.c1, c2: area.c1 };
    const categories = byColumn
      ? headCol && { ...body, c1: area.c1, c2: area.c1 }
      : headRow && { ...body, r1: area.r1, r2: area.r1 };
    return {
      nameRef: name ? ref(name) : null,
      name: name ? '' : `Series ${i + 1}`,
      categories: categories ? ref(categories) : null,
      values: ref(line),
      color: kind === 'pie' ? null : COLORS[i % COLORS.length],
    };
  });
}

/** Round steps for an axis that covers the values. */
export function scale(min: number, max: number, count = 5): { ticks: number[]; min: number; max: number } {
  if (!Number.isFinite(min) || !Number.isFinite(max)) [min, max] = [0, 1];
  if (min === max) [min, max] = min === 0 ? [0, 1] : [Math.min(0, min), Math.max(0, max)];
  const rough = (max - min) / count;
  const power = 10 ** Math.floor(Math.log10(rough));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * power).find((s) => s >= rough * 0.999) ?? power * 10;
  const first = Math.floor(min / step + 1e-9);
  const last = Math.ceil(max / step - 1e-9);
  const ticks = Array.from({ length: last - first + 1 }, (_, i) =>
    Number(((first + i) * step).toPrecision(12)),
  );
  return { ticks, min: ticks[0], max: ticks[ticks.length - 1] };
}

const plain = new Intl.NumberFormat('en-US', { maximumFractionDigits: 6 });
const compact = new Intl.NumberFormat('en-US', { notation: 'compact', maximumFractionDigits: 2 });
export const label = (value: number) => plain.format(value);
export const axisLabels = (ticks: number[]) =>
  ticks.map((t) => (Math.max(...ticks.map(Math.abs)) >= 10_000 ? compact.format(t) : plain.format(t)));

/** Lowest and highest value to draw, with stacked series added up. */
export function extremes(data: SeriesData[], stacked: boolean): [number, number] {
  if (!stacked) {
    const all = data.flatMap((s) => s.values.filter((v): v is number => v !== null));
    return all.length
      ? all.reduce(([a, b], v) => [Math.min(a, v), Math.max(b, v)], [Infinity, -Infinity])
      : [0, 1];
  }
  let [low, high] = [0, 0];
  const count = Math.max(0, ...data.map((s) => s.values.length));
  for (let i = 0; i < count; i++) {
    let [down, up] = [0, 0];
    for (const s of data) {
      const v = s.values[i] ?? 0;
      if (v < 0) down += v;
      else up += v;
    }
    low = Math.min(low, down);
    high = Math.max(high, up);
  }
  return [low, high];
}
