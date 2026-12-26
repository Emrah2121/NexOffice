import type { Area } from './types';

export const MAX_ROWS = 1_048_576;
export const MAX_COLS = 16_384;

export function columnName(col: number): string {
  let name = '';
  for (let n = col + 1; n > 0; n = Math.floor((n - 1) / 26)) {
    name = String.fromCharCode(65 + ((n - 1) % 26)) + name;
  }
  return name;
}

export const cellName = (row: number, col: number) => `${columnName(col)}${row + 1}`;

export function areaName(area: Area): string {
  if (area.r1 === 0 && area.r2 === MAX_ROWS - 1) return `${columnName(area.c1)}:${columnName(area.c2)}`;
  if (area.c1 === 0 && area.c2 === MAX_COLS - 1) return `${area.r1 + 1}:${area.r2 + 1}`;
  const first = cellName(area.r1, area.c1);
  return isCell(area) ? first : `${first}:${cellName(area.r2, area.c2)}`;
}

/** The same with `$` marks, as charts store it. */
export const absoluteName = (area: Area) => areaName(area).replace(/([A-Z]+)(\d+)/g, '$$$1$$$2');

export const quoteSheet = (name: string) =>
  /^[\p{L}_][\p{L}\p{N}_.]*$/u.test(name) && !/^[A-Z]{1,3}\d+$|^R\d*C\d*$/i.test(name)
    ? name
    : `'${name.replaceAll("'", "''")}'`;

function columnIndex(name: string): number {
  let col = 0;
  for (const letter of name.toUpperCase()) col = col * 26 + letter.charCodeAt(0) - 64;
  return col - 1;
}

/** Reads `B2`, `A1:C5`, `A:C` or `2:4`. */
export function parseArea(text: string): Area | null {
  const clean = text.trim().replaceAll('$', '');
  let match = /^([A-Z]{1,3})(\d{1,7})(?::([A-Z]{1,3})(\d{1,7}))?$/i.exec(clean);
  let area: Area | null = null;
  if (match) {
    const [, a, b, c = a, d = b] = match;
    area = normal(Number(b) - 1, columnIndex(a), Number(d) - 1, columnIndex(c));
  } else if ((match = /^([A-Z]{1,3}):([A-Z]{1,3})$/i.exec(clean))) {
    area = normal(0, columnIndex(match[1]), MAX_ROWS - 1, columnIndex(match[2]));
  } else if ((match = /^(\d{1,7}):(\d{1,7})$/.exec(clean))) {
    area = normal(Number(match[1]) - 1, 0, Number(match[2]) - 1, MAX_COLS - 1);
  }
  return area && area.r1 >= 0 && area.r2 < MAX_ROWS && area.c2 < MAX_COLS ? area : null;
}

/** An area from two opposite corners in any order. */
export const normal = (r1: number, c1: number, r2: number, c2: number): Area => ({
  r1: Math.min(r1, r2),
  c1: Math.min(c1, c2),
  r2: Math.max(r1, r2),
  c2: Math.max(c1, c2),
});

export const isCell = (a: Area) => a.r1 === a.r2 && a.c1 === a.c2;
export const contains = (a: Area, row: number, col: number) =>
  row >= a.r1 && row <= a.r2 && col >= a.c1 && col <= a.c2;
export const touches = (a: Area, b: Area) => a.r1 <= b.r2 && b.r1 <= a.r2 && a.c1 <= b.c2 && b.c1 <= a.c2;
export const same = (a: Area, b: Area) => a.r1 === b.r1 && a.c1 === b.c1 && a.r2 === b.r2 && a.c2 === b.c2;
export const union = (a: Area, b: Area): Area => ({
  r1: Math.min(a.r1, b.r1),
  c1: Math.min(a.c1, b.c1),
  r2: Math.max(a.r2, b.r2),
  c2: Math.max(a.c2, b.c2),
});

/** Grows an area until no merged cell crosses its edge. */
export function expand(area: Area, merges: Area[]): Area {
  // Whole rows and columns stay as they are.
  if (area.r2 - area.r1 === MAX_ROWS - 1 || area.c2 - area.c1 === MAX_COLS - 1) return area;
  let now = area;
  for (;;) {
    const next = merges.reduce((a, m) => (touches(a, m) ? union(a, m) : a), now);
    if (same(next, now)) return now;
    now = next;
  }
}

/** References of the formula's own sheet, for showing what it reads. */
export function referencesIn(formula: string): { area: Area; start: number; end: number }[] {
  if (!formula.startsWith('=')) return [];
  const found = [];
  const pattern =
    /"(?:[^"]|"")*"|(?:'(?:[^']|'')+'|[\p{L}\p{N}_.]+)!|(\$?[A-Z]{1,3}\$?\d{1,7}(?::\$?[A-Z]{1,3}\$?\d{1,7})?)(?![\p{L}\p{N}_(!])|[\p{L}\p{N}_.]+/giu;
  let foreign = false;
  for (const match of formula.matchAll(pattern)) {
    const area = match[1] ? parseArea(match[1]) : null;
    if (area && !foreign) found.push({ area, start: match.index, end: match.index + match[0].length });
    foreign = match[0].endsWith('!');
  }
  return found;
}
