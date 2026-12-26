import { beforeEach, expect, test } from 'vitest';
import { backend, callsTo, openedDoc, resetBackend } from '../../test-backend';
import { Tab } from '../app.svelte';
import { absoluteName, areaName, columnName, expand, parseArea, quoteSheet, referencesIn } from './address';
import { Axis, rowPixels } from './axis';
import { extremes, scale, seriesFor } from './charts';
import { PLAIN, SheetEditor } from './editor.svelte';
import { split } from './print';
import { templateEdits } from './templates';
import type { BookInfo, CellView, SheetInfo } from './types';

const sheet = (name: string, extra: Partial<SheetInfo> = {}): SheetInfo => ({
  name,
  hidden: false,
  foreign: false,
  used: [4, 3],
  defaultWidth: 11.43,
  defaultHeight: 15,
  cols: [],
  rows: [],
  merges: [],
  freeze: [0, 0],
  filter: null,
  gridLines: true,
  page: { landscape: false, paper: 9, fitWidth: false, gridLines: false, headings: false },
  objects: [],
  ...extra,
});
const cell = (r: number, c: number, t: string, a: CellView['a'] = 'l') => ({ r, c, t, a, s: 0 }) as CellView;

function open(cells: CellView[] = [], sheets = [sheet('Sheet1'), sheet('Two')]) {
  const info = { sheets, active: 0 } as unknown as BookInfo;
  Object.assign(backend, {
    sheet_window: ({ areas, known }: Record<string, unknown>) =>
      (areas as unknown[]).map((_, i) => ({
        cells: i === 0 ? cells : [],
        styles: known === 0 && i === 0 ? [PLAIN] : [],
        rowStyles: [],
        colStyles: [],
      })),
    sheet_detail: ({ row, col }: Record<string, unknown>) => ({
      detail: { input: cells.find((c) => c.r === row && c.c === col)?.t ?? '', style: PLAIN, kept: false },
      stats: { filled: 0, numbers: 0, sum: 0, min: 0, max: 0 },
    }),
    sheet_apply: () => ({ applied: { areas: [] }, info: null, canUndo: 'Typing', canRedo: null }),
    sheet_activate: () => null,
    sheet_charts: () => [],
  });
  const opened = openedDoc(info, { kind: 'spreadsheet', format: 'xlsx' });
  return new SheetEditor(new Tab(opened), info);
}
beforeEach(resetBackend);

test('addresses', () => {
  expect([0, 25, 26, 701, 702, 16383].map(columnName)).toEqual(['A', 'Z', 'AA', 'ZZ', 'AAA', 'XFD']);
  for (const name of ['A1', 'B2:C9', 'XFD1048576', 'C:E', '3:7']) {
    expect(areaName(parseArea(name)!)).toBe(name);
  }
  expect(parseArea('c9:$b$2')).toEqual(parseArea('B2:C9'));
  for (const wrong of ['', 'A0', 'XFE1', 'A1048577', 'hello', 'A1:']) expect(parseArea(wrong)).toBeNull();
  expect(absoluteName(parseArea('A1:B2')!)).toBe('$A$1:$B$2');
  expect([quoteSheet('Data'), quoteSheet("Bob's list")]).toEqual(['Data', "'Bob''s list'"]);
  const merged = expand(parseArea('A1:B2')!, [parseArea('B2:D4')!, parseArea('D4:E5')!]);
  expect(areaName(merged)).toBe('A1:E5');
});

test('references are found outside of texts', () => {
  const formula = '=SUM(A1:B2)+"C3"&d4+LOG10(E5)';
  expect(referencesIn(formula).map((r) => formula.slice(r.start, r.end))).toEqual(['A1:B2', 'd4', 'E5']);
});

test('positions with changed and hidden rows', () => {
  const axis = new Axis(
    100,
    20,
    [
      [2, 3, 30, false],
      [5, 6, null, true],
    ],
    rowPixels,
  );
  expect([0, 2, 3, 4, 5, 7, 8].map((i) => axis.offset(i))).toEqual([0, 40, 80, 120, 140, 140, 160]);
  expect([0, 39, 40, 119, 120, 141, 1e9].map((x) => axis.at(x))).toEqual([0, 1, 2, 3, 4, 7, 99]);
  expect([axis.next(5, 1), axis.next(6, -1), axis.next(4, 1)]).toEqual([7, 4, 4]);
  expect(axis.total).toBe(axis.offset(100));
  for (let i = 0; i < 100; i++) if (axis.size(i)) expect(axis.at(axis.offset(i))).toBe(i);
});

test('axis steps are round and cover the values', () => {
  expect(scale(0, 950).ticks).toEqual([0, 200, 400, 600, 800, 1000]);
  expect(scale(-3, 7).ticks[0]).toBeLessThanOrEqual(-3);
  expect(scale(0, 0).ticks.length).toBeGreaterThan(1);
  expect(scale(0, 0.3).ticks.at(-1)).toBeCloseTo(0.3);
  const data = [
    { name: 'a', categories: [], values: [1, -2] },
    { name: 'b', categories: [], values: [3, null] },
  ];
  expect(extremes(data as never, false)).toEqual([-2, 3]);
  expect(extremes(data as never, true)).toEqual([-2, 4]);
});

test('chart series follow the layout of the table', async () => {
  const editor = open([
    cell(0, 0, 'Month'),
    cell(0, 1, 'North'),
    cell(0, 2, 'South'),
    cell(1, 0, 'Jan'),
    cell(1, 1, '1', 'r'),
    cell(1, 2, '2', 'r'),
    cell(2, 0, 'Feb'),
    cell(2, 1, '3', 'r'),
    cell(2, 2, '4', 'r'),
    cell(3, 0, 'Mar'),
    cell(3, 1, '3', 'r'),
    cell(3, 2, '4', 'r'),
  ]);
  const series = await seriesFor(editor.cells, 'My data', parseArea('A1:C4')!, 'column');
  expect(series.map((s) => [s.nameRef, s.categories, s.values])).toEqual([
    ["'My data'!$B$1", "'My data'!$A$2:$A$4", "'My data'!$B$2:$B$4"],
    ["'My data'!$C$1", "'My data'!$A$2:$A$4", "'My data'!$C$2:$C$4"],
  ]);
});

test('typing goes to the selected cell, and Enter returns under the first Tab', async () => {
  const editor = open();
  editor.goTo(2, 1);
  for (const [text, tab] of [
    ['a', true],
    ['b', false],
  ] as const) {
    await editor.edit(text);
    editor.commit();
    if (tab) editor.advance(0, 1);
    else editor.advance(1, 0);
  }
  await editor.settled();
  expect(callsTo('sheet_apply').map((a) => a.edit)).toEqual([
    { do: 'input', sheet: 0, cells: [{ row: 2, col: 1, text: 'a' }] },
    { do: 'input', sheet: 0, cells: [{ row: 2, col: 2, text: 'b' }] },
  ]);
  expect(editor.where).toBe('B4');
  expect(editor.canUndo).toBe('Typing');
});

test('finishing stores the open cell and waits for it, and tells when it is refused', async () => {
  const editor = open();
  const apply = backend.sheet_apply;
  let stored = false;
  backend.sheet_apply = async (args) => {
    await new Promise((done) => setTimeout(done, 20));
    stored = true;
    return apply(args);
  };
  await editor.edit('last');
  expect(await editor.finish()).toBe(true);
  expect(stored).toBe(true);
  expect(editor.tab.dirty).toBe(true);
  backend.sheet_apply = () => Promise.reject({ code: 'invalid', message: 'No' });
  await editor.edit('=(');
  expect(await editor.finish()).toBe(false);
  expect(editor.draft?.text).toBe('=(');
  backend.sheet_apply = apply;
});

test('the name box goes to other sheets and refuses nonsense', () => {
  const editor = open();
  expect(editor.visit('B2:C3')).toBe(true);
  expect(editor.where).toBe('B2:C3');
  expect(editor.visit('nothing like a range')).toBe(false);
  expect(editor.where).toBe('B2:C3');
});

test('pages hold whole rows', () => {
  expect(split([10, 10, 10, 10, 10], 25)).toEqual([
    [0, 1],
    [2, 3],
    [4, 4],
  ]);
  // A row taller than the page still gets one.
  expect(split([50, 10], 25)).toEqual([
    [0, 0],
    [1, 1],
  ]);
  expect(split([], 25)).toEqual([]);
});

test('templates exist for every offered sheet template', () => {
  for (const id of ['budget', 'invoice', 'schedule']) expect(templateEdits(id).length).toBeGreaterThan(5);
});
