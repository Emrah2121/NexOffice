import type { Editor, Tab } from '$lib/app.svelte';
import { feedback } from '$lib/feedback.svelte';
import { asError, ipc } from '$lib/ipc';
import type { Command } from '$lib/shortcuts';
import type { Opened, PageSize } from '$lib/types';
import {
  absoluteName,
  areaName,
  cellName,
  contains,
  expand,
  isCell,
  MAX_COLS,
  MAX_ROWS,
  normal,
  parseArea,
  quoteSheet,
  same,
} from './address';
import { Axis, columnPixels, rowPixels } from './axis';
import { seriesFor } from './charts';
import { Cells } from './cells';
import { renderPrint } from './print';
import type {
  Applied,
  Area,
  BookInfo,
  CellStyle,
  Change,
  Chart,
  ChartKind,
  Detail,
  Edit,
  SeriesData,
  SheetInfo,
  SortKey,
  Stats,
  StylePatch,
} from './types';

export interface Selection {
  /** The last one is where Shift+arrow works. */
  areas: Area[];
  /** The active cell. */
  row: number;
  col: number;
  /** The corner that Shift+arrow moves. */
  toRow: number;
  toCol: number;
}

export interface Draft {
  sheet: number;
  row: number;
  col: number;
  text: string;
  /** Started by typing: arrow keys finish the entry. */
  quick: boolean;
  /** Typed in the formula bar. */
  bar: boolean;
}

interface Clip {
  doc: string;
  sheet: number;
  area: Area;
  cut: boolean;
  text: string;
}

/** Cells copied inside NexOffice, shared by all open workbooks. */
class Clipboard {
  clip = $state.raw<Clip | null>(null);
}
export const clipboard = new Clipboard();

const at = (row: number, col: number): Selection => ({
  areas: [{ r1: row, c1: col, r2: row, c2: col }],
  row,
  col,
  toRow: row,
  toCol: col,
});

const lines = (text: string) => text.replace(/\r\n?/g, '\n').replace(/\n$/, '');

export class SheetEditor implements Editor {
  readonly tab: Tab;
  readonly cells: Cells;
  info = $state.raw<BookInfo>(null!);
  index = $state(0);
  selection = $state.raw<Selection>(at(0, 0));
  detail = $state.raw<Detail | null>(null);
  stats = $state.raw<Stats | null>(null);
  draft = $state.raw<Draft | null>(null);
  /** Scroll position beyond the frozen part, in unzoomed pixels. */
  scroll = $state.raw({ x: 0, y: 0 });
  zoom = $state(1);
  /** Chart or picture that is selected. */
  object = $state<number | null>(null);
  charts = $state.raw<Record<number, SeriesData[]>>({});
  canUndo = $state<string | null>(null);
  canRedo = $state<string | null>(null);
  dialog = $state.raw<string | null>(null);
  findOpen = $state(false);
  replaceOpen = $state(false);
  /** Set by the grid. */
  size = { width: 800, height: 500 };
  focusGrid: () => void = () => {};
  focusBar: () => void = () => {};
  field: () => HTMLTextAreaElement | null = () => null;
  #views: Record<string, { selection: Selection; scroll: { x: number; y: number } }> = {};
  #queue: Promise<unknown> = Promise.resolve();
  #asking = false;
  #askAgain = false;
  #tabStart: number | null = null;
  #charting = 0;

  readonly sheet = $derived(this.info.sheets[this.index]);
  readonly cols = $derived(
    new Axis(MAX_COLS, columnPixels(this.sheet.defaultWidth), this.sheet.cols, columnPixels),
  );
  readonly rows = $derived(
    new Axis(MAX_ROWS, rowPixels(this.sheet.defaultHeight), this.sheet.rows, rowPixels),
  );
  readonly area = $derived(this.selection.areas[this.selection.areas.length - 1]);
  readonly style = $derived<CellStyle>(this.detail?.style ?? PLAIN);

  constructor(tab: Tab, info: BookInfo) {
    this.tab = tab;
    this.cells = new Cells(tab.id, () => this.index);
    this.#take(info);
    this.index = info.active;
    this.ask();
  }

  content() {
    return null;
  }

  /** The workbook lives in Rust, so everything typed has to arrive there first. */
  async finish() {
    this.commit();
    await this.settled();
    return !this.draft;
  }

  dispose() {
    if (clipboard.clip?.doc === this.tab.id) clipboard.clip = null;
    this.focusGrid = () => {};
  }

  fail(error: unknown) {
    feedback.toast(asError(error).message, 'error');
  }

  // ------------------------------------------------------------ changes

  #take(info: BookInfo) {
    this.info = info;
    this.canUndo = info.canUndo;
    this.canRedo = info.canRedo;
    if (!info.sheets[this.index] || info.sheets[this.index].hidden || info.sheets[this.index].foreign) {
      this.index = info.active;
    }
  }

  #changed(change: Change) {
    const before = this.sheet.name;
    if (change.info) {
      const { active, sheets } = change.info;
      // Keep showing the same sheet, unless the change was about the sheets themselves.
      const structural = sheets.length !== this.info.sheets.length || sheets[this.index]?.name !== before;
      this.#take(change.info);
      if (structural) this.#show(active);
    }
    this.canUndo = change.canUndo;
    this.canRedo = change.canRedo;
    this.cells.stale();
    this.tab.touch();
    this.ask();
    void this.loadCharts();
  }

  /** Runs after everything that was started before, so edits stay in order. */
  #next<T>(work: () => Promise<T>): Promise<T> {
    const result = this.#queue.then(work);
    this.#queue = result.catch(() => undefined);
    return result;
  }

  /** Resolves to null when the change was refused. */
  apply(edit: Edit, failed?: (message: string) => void): Promise<Applied | null> {
    return this.#next(async () => {
      try {
        const change = await ipc.sheetApply(this.tab.id, edit);
        this.#changed(change);
        if (change.applied?.circular) {
          feedback.toast('A formula refers to its own cell, so it cannot be calculated.', 'warning');
        }
        return change.applied;
      } catch (error) {
        if (failed) failed(asError(error).message);
        else this.fail(error);
        return null;
      }
    });
  }

  #history(redo: boolean) {
    this.cancel();
    void this.#next(async () => {
      try {
        this.#changed(await ipc.sheetUndo(this.tab.id, redo));
      } catch (error) {
        this.fail(error);
      }
    });
  }
  undo = () => {
    if (this.canUndo) this.#history(false);
  };
  redo = () => {
    if (this.canRedo) this.#history(true);
  };

  /** Waits until every edit so far has been made. */
  settled = () => this.#queue;

  format = (patch: StylePatch) =>
    void this.apply({ do: 'format', sheet: this.index, areas: this.selection.areas, patch });

  clear = (what: 'all' | 'contents' | 'formats') =>
    void this.apply({ do: 'clear', sheet: this.index, areas: this.selection.areas, what });

  toggle(key: 'bold' | 'italic' | 'underline' | 'strike' | 'wrap') {
    this.format({ [key]: !this.style[key] });
  }

  stepSize(step: 1 | -1) {
    const sizes = [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36, 48, 72];
    const now = this.style.size;
    const next = step > 0 ? sizes.find((s) => s > now) : sizes.findLast((s) => s < now);
    if (next) this.format({ size: next });
  }

  /** Adds or removes decimal places in the number format. */
  stepDecimals(step: 1 | -1) {
    let code = this.style.format;
    if (code === 'General' || code === '@') {
      const shown = this.cells.get(this.selection.row, this.selection.col)?.t ?? '';
      const now = /\.(\d+)$/.exec(shown)?.[1].length ?? 0;
      code = now ? `0.${'0'.repeat(now)}` : '0';
    }
    const next = code
      .split(';')
      .map((part) => {
        const decimals = /\.(0+)/.exec(part)?.[1].length ?? 0;
        const wanted = Math.min(15, Math.max(0, decimals + step));
        const fraction = wanted ? `.${'0'.repeat(wanted)}` : '';
        if (decimals) return part.replace(/\.0+/, fraction);
        return part.replace(/([0#])(?=[^0#]*$)/, `$1${fraction}`);
      })
      .join(';');
    if (next !== this.style.format) this.format({ format: next });
  }

  merge() {
    const { area } = this;
    if (this.sheet.merges.some((m) => same(m, area))) {
      void this.apply({ do: 'unmerge', sheet: this.index, area });
    } else if (!isCell(area)) {
      void this.apply({ do: 'merge', sheet: this.index, area });
    }
  }

  /** Rows or columns covered by the selection. */
  lines(rows: boolean): [first: number, count: number] {
    const { area } = this;
    return rows ? [area.r1, area.r2 - area.r1 + 1] : [area.c1, area.c2 - area.c1 + 1];
  }

  insert(rows: boolean) {
    const [first, count] = this.lines(rows);
    if (count > 10_000) return feedback.toast('Select fewer rows or columns to insert.', 'error');
    void this.apply({ do: 'insert', sheet: this.index, rows, at: first, count });
  }
  remove(rows: boolean) {
    const [first, count] = this.lines(rows);
    void this.apply({ do: 'delete', sheet: this.index, rows, at: first, count });
  }
  hide(rows: boolean, hidden: boolean) {
    const [first, count] = this.lines(rows);
    void this.apply({ do: 'hide', sheet: this.index, rows, first, last: first + count - 1, hidden });
  }
  /** `size` is in unzoomed pixels. */
  resize(rows: boolean, first: number, last: number, size: number | null) {
    const value = size === null ? null : rows ? (size * 3) / 4 : size / 7;
    void this.apply({ do: 'resize', sheet: this.index, rows, first, last, size: value });
  }

  /** The selection, or the filled block around a single cell. */
  async block(): Promise<Area> {
    if (!isCell(this.area) && !this.sheet.merges.some((m) => same(m, this.area))) return this.area;
    await this.settled();
    return ipc.sheetRegion(this.tab.id, this.index, this.selection.row, this.selection.col);
  }

  /** Whether the first row looks like headings: all text, above something that is not. */
  async hasHeader(area: Area): Promise<boolean> {
    if (area.r1 === area.r2) return false;
    const c2 = Math.min(area.c2, area.c1 + 200);
    const cells = await this.cells.read({ ...area, r2: area.r1 + 1, c2 });
    const row = (r: number) => cells.filter((c) => c.r === r && c.t !== '');
    const [first, second] = [row(area.r1), row(area.r1 + 1)];
    if (!first.length || first.some((c) => c.a !== 'l')) return false;
    const bold = (list: typeof first) => list.every((c) => this.cells.styles[c.s]?.bold);
    return second.some((c) => c.a === 'r') || (bold(first) && !bold(second));
  }

  async sort(descending: boolean) {
    try {
      const { selection, index: sheet } = this;
      const area = await this.block();
      const keys: SortKey[] = [{ col: selection.col, descending }];
      const header = await this.hasHeader(area);
      const done = await this.apply({ do: 'sort', sheet, area, keys, header });
      if (done && this.selection === selection) this.select(area);
    } catch (error) {
      this.fail(error);
    }
  }

  async toggleFilter() {
    try {
      const area = this.sheet.filter ? null : await this.block();
      if (area && area.r1 === area.r2) {
        feedback.toast('Select a cell in a list with headings first.', 'info');
        return;
      }
      await this.apply({ do: 'setFilter', sheet: this.index, area });
    } catch (error) {
      this.fail(error);
    }
  }

  freeze(rows: number, cols: number) {
    this.scroll = { x: 0, y: 0 };
    void this.apply({ do: 'freeze', sheet: this.index, rows, cols });
  }

  async addChart(kind: ChartKind) {
    try {
      const area = await this.block();
      const series = await seriesFor(this.cells, this.sheet.name, area, kind);
      if (!series.length) {
        feedback.toast('Select cells with numbers first.', 'info');
        return;
      }
      const chart: Chart = {
        kind,
        stacked: false,
        title: null,
        legend: series.length > 1 || kind === 'pie',
        series,
      };
      // Beside the data if there is room in view, otherwise below its first row.
      const row = this.rows.next(Math.max(area.r1, this.rows.at(this.#top())), 1);
      const from = { row, col: Math.min(area.c2 + 2, MAX_COLS - 1), dx: 0, dy: 0 };
      const to = this.place(from, 480, 288);
      if (await this.apply({ do: 'addChart', sheet: this.index, chart, from, to })) {
        this.object = this.sheet.objects.at(-1)?.id ?? null;
        this.reveal(from.row, from.col);
      }
    } catch (error) {
      this.fail(error);
    }
  }

  /** The corner that lies `width` by `height` pixels beyond another. */
  place(from: { row: number; col: number; dx: number; dy: number }, width: number, height: number) {
    const x = this.cols.offset(from.col) + from.dx / EMU + width;
    const y = this.rows.offset(from.row) + from.dy / EMU + height;
    return this.corner(x, y);
  }
  corner(x: number, y: number) {
    const col = this.cols.at(x);
    const row = this.rows.at(y);
    return {
      row,
      col,
      dx: Math.max(0, Math.round((x - this.cols.offset(col)) * EMU)),
      dy: Math.max(0, Math.round((y - this.rows.offset(row)) * EMU)),
    };
  }

  async loadCharts() {
    const turn = ++this.#charting;
    const objects = this.sheet.objects.filter((o) => o.chart);
    if (!objects.length) return;
    try {
      const data = await ipc.sheetCharts(
        this.tab.id,
        objects.map((o) => o.chart as Chart),
      );
      if (turn === this.#charting) this.charts = Object.fromEntries(objects.map((o, i) => [o.id, data[i]]));
    } catch (error) {
      this.fail(error);
    }
  }

  // ------------------------------------------------------------ sheets

  #show(index: number) {
    const target = this.info.sheets[index];
    if (!target || target.hidden || target.foreign) return;
    this.index = index;
    const view = this.#views[target.name];
    this.selection = view?.selection ?? at(0, 0);
    this.scroll = view?.scroll ?? { x: 0, y: 0 };
    this.object = null;
    this.charts = {};
    this.cells.reset();
  }

  activate(index: number) {
    if (index === this.index) return;
    const formula = this.draft?.text.startsWith('=');
    if (this.draft && !formula) this.commit();
    this.#views[this.sheet.name] = { selection: this.selection, scroll: this.scroll };
    this.#show(index);
    if (this.draft) {
      // The formula stays open, so cells of this sheet can be picked for it.
      this.draft = { ...this.draft, bar: true };
      this.focusBar();
    }
    void this.#next(() => ipc.sheetActivate(this.tab.id, index)).catch((e) => this.fail(e));
    this.ask();
    void this.loadCharts();
  }

  stepSheet(step: number) {
    const shown = this.info.sheets.flatMap((s, i) => (s.hidden || s.foreign ? [] : [i]));
    const now = shown.indexOf(this.index);
    const next = shown[now + step];
    if (next !== undefined) this.activate(next);
  }

  // ------------------------------------------------------------ selection

  /** Asks for the contents and sums of the selection. Only the latest answer matters. */
  ask() {
    if (this.#asking) {
      this.#askAgain = true;
      return;
    }
    this.#asking = true;
    const { row, col, areas } = this.selection;
    const sheet = this.index;
    ipc
      .sheetDetail(this.tab.id, sheet, row, col, areas)
      .then(({ detail, stats }) => {
        if (this.#askAgain) return;
        this.detail = detail;
        this.stats = stats;
      })
      .catch((error) => this.fail(error))
      .finally(() => {
        this.#asking = false;
        if (this.#askAgain) {
          this.#askAgain = false;
          this.ask();
        }
      });
  }

  #select(selection: Selection) {
    this.selection = selection;
    this.object = null;
    this.ask();
  }

  select(area: Area, add = false) {
    const wide = expand(area, this.sheet.merges);
    this.#tabStart = null;
    this.#select({
      areas: add ? [...this.selection.areas, wide] : [wide],
      row: area.r1,
      col: area.c1,
      toRow: area.r2,
      toCol: area.c2,
    });
  }

  /** Extends the current area to a cell. */
  extend(row: number, col: number) {
    const s = this.selection;
    const area = expand(normal(s.row, s.col, row, col), this.sheet.merges);
    this.#select({ ...s, areas: [...s.areas.slice(0, -1), area], toRow: row, toCol: col });
  }

  selectLines(rows: boolean, first: number, last: number, add = false) {
    const area = rows ? normal(first, 0, last, MAX_COLS - 1) : normal(0, first, MAX_ROWS - 1, last);
    this.#select({
      areas: add ? [...this.selection.areas, area] : [area],
      row: rows ? first : this.rows.at(this.#top()),
      col: rows ? this.cols.at(this.#left()) : first,
      toRow: rows ? last : MAX_ROWS - 1,
      toCol: rows ? MAX_COLS - 1 : last,
    });
  }

  async selectAll() {
    const all = normal(0, 0, MAX_ROWS - 1, MAX_COLS - 1);
    const region = isCell(this.area) ? await this.block().catch(() => all) : all;
    const { row, col } = this.selection;
    const area = isCell(region) ? all : region;
    this.#select({ areas: [area], row, col, toRow: area.r2, toCol: area.c2 });
  }

  goTo(row: number, col: number) {
    this.select({ r1: row, c1: col, r2: row, c2: col });
    this.reveal(row, col);
  }

  /** Moves the active cell, or the far corner when extending. */
  move(down: number, right: number, extend = false) {
    const s = this.selection;
    const [row, col] = extend ? [s.toRow, s.toCol] : [s.row, s.col];
    const merge = this.sheet.merges.find((m) => contains(m, row, col));
    // Leaves a merged cell from the side it moves to.
    const from = merge
      ? [down > 0 ? merge.r2 : down < 0 ? merge.r1 : row, right > 0 ? merge.c2 : right < 0 ? merge.c1 : col]
      : [row, col];
    const clamp = (v: number, max: number) => Math.max(0, Math.min(max - 1, v));
    const nextRow = down ? this.rows.next(clamp(from[0] + down, MAX_ROWS), down > 0 ? 1 : -1) : from[0];
    const nextCol = right ? this.cols.next(clamp(from[1] + right, MAX_COLS), right > 0 ? 1 : -1) : from[1];
    this.#go(nextRow, nextCol, extend);
  }

  #go(row: number, col: number, extend: boolean) {
    if (extend) {
      this.extend(row, col);
    } else {
      const merge = this.sheet.merges.find((m) => contains(m, row, col));
      const tabStart = this.#tabStart;
      this.select({ r1: merge?.r1 ?? row, c1: merge?.c1 ?? col, r2: merge?.r1 ?? row, c2: merge?.c1 ?? col });
      this.#tabStart = tabStart;
    }
    this.reveal(row, col);
  }

  async jump(down: number, right: number, extend: boolean) {
    const s = this.selection;
    const [row, col] = extend ? [s.toRow, s.toCol] : [s.row, s.col];
    try {
      await this.settled();
      const [r, c] = await ipc.sheetEdge(this.tab.id, this.index, row, col, down, right);
      this.#go(r, c, extend);
    } catch (error) {
      this.fail(error);
    }
  }

  /** Enter and Tab: the next cell, staying inside a larger selection. */
  advance(down: number, right: number) {
    const s = this.selection;
    const { area } = this;
    const merged = this.sheet.merges.some((m) => same(m, area));
    if (s.areas.length > 1 || isCell(area) || merged) {
      if (right && this.#tabStart === null) this.#tabStart = s.col;
      if (down && this.#tabStart !== null) {
        const start = this.#tabStart;
        this.#tabStart = null;
        this.#go(Math.max(0, Math.min(MAX_ROWS - 1, s.row + down)), start, false);
        return;
      }
      this.move(down, right);
      return;
    }
    const [rows, cols] = [area.r2 - area.r1 + 1, area.c2 - area.c1 + 1];
    const [r, c] = [s.row - area.r1, s.col - area.c1];
    const count = rows * cols;
    const now = down ? c * rows + r : r * cols + c;
    const next = (now + down + right + count) % count;
    const row = area.r1 + (down ? next % rows : Math.floor(next / cols));
    const col = area.c1 + (down ? Math.floor(next / rows) : next % cols);
    this.#select({ ...s, row, col });
    this.reveal(row, col);
  }

  page(step: number, extend: boolean) {
    const rows = Math.max(1, Math.floor(this.size.height / this.zoom / this.rows.base) - 2);
    this.move(step * rows, 0, extend);
  }

  // ------------------------------------------------------------ scrolling

  readonly frozen = $derived({
    x: this.cols.offset(this.sheet.freeze[1]),
    y: this.rows.offset(this.sheet.freeze[0]),
  });
  #left = () => this.frozen.x + this.scroll.x;
  #top = () => this.frozen.y + this.scroll.y;

  /** Size of everything worth scrolling to. */
  readonly extent = $derived.by(() => {
    const [rows, cols] = this.sheet.used;
    let x = this.cols.offset(Math.min(MAX_COLS, cols + 5));
    let y = this.rows.offset(Math.min(MAX_ROWS, rows + 20));
    for (const o of this.sheet.objects) {
      x = Math.max(x, this.cols.offset(Math.min(MAX_COLS, o.to.col + 2)));
      y = Math.max(y, this.rows.offset(Math.min(MAX_ROWS, o.to.row + 3)));
    }
    return { x: x - this.frozen.x, y: y - this.frozen.y };
  });

  scrollTo(x: number, y: number) {
    // Whole pixels keep the lines sharp.
    const limitX = this.cols.total - this.frozen.x - this.view().width / 2;
    const limitY = this.rows.total - this.frozen.y - this.view().height / 2;
    const next = {
      x: Math.round(Math.max(0, Math.min(limitX, x))),
      y: Math.round(Math.max(0, Math.min(limitY, y))),
    };
    if (next.x !== this.scroll.x || next.y !== this.scroll.y) this.scroll = next;
  }

  /** Unzoomed size of the part that scrolls. */
  view() {
    return {
      width: Math.max(20, this.size.width / this.zoom - this.frozen.x),
      height: Math.max(20, this.size.height / this.zoom - this.frozen.y),
    };
  }

  reveal(row: number, col: number) {
    const view = this.view();
    let { x, y } = this.scroll;
    if (col >= this.sheet.freeze[1]) {
      const start = this.cols.offset(col) - this.frozen.x;
      const end = start + this.cols.size(col);
      if (end > x + view.width) x = end - view.width;
      if (start < x) x = start;
    }
    if (row >= this.sheet.freeze[0]) {
      const start = this.rows.offset(row) - this.frozen.y;
      const end = start + this.rows.size(row);
      if (end > y + view.height) y = end - view.height;
      if (start < y) y = start;
    }
    // Rounding down could cut off the last pixel.
    this.scrollTo(Math.ceil(x), Math.ceil(y));
  }

  // ------------------------------------------------------------ typing

  /** Opens the active cell. `text` replaces its content. */
  async edit(text?: string, bar = false) {
    if (this.draft) return;
    const { row, col } = this.selection;
    const draft = { sheet: this.index, row, col, quick: text !== undefined, bar };
    this.object = null;
    if (text !== undefined) {
      this.draft = { ...draft, text };
      return;
    }
    try {
      await this.settled();
      const { detail } = await ipc.sheetDetail(this.tab.id, this.index, row, col, []);
      if (detail.kept) {
        feedback.toast(
          'This formula uses something NexOffice cannot calculate. Its last value is kept unless you replace it.',
          'info',
        );
      }
      // Typing may have begun while the text was fetched.
      if (!this.draft) this.draft = { ...draft, text: detail.input };
    } catch (error) {
      this.fail(error);
    }
  }

  type(text: string) {
    if (this.draft) this.draft = { ...this.draft, text };
  }

  cancel() {
    if (!this.draft) return;
    const { sheet } = this.draft;
    this.draft = null;
    if (sheet !== this.index) this.activate(sheet);
    this.focusGrid();
  }

  /** Stores what was typed. If it is refused, the cell opens again with the same text. */
  commit(fill = false) {
    const draft = this.draft;
    if (!draft) return;
    this.draft = null;
    if (draft.sheet !== this.index) this.activate(draft.sheet);
    const unchanged = !draft.quick && !fill && draft.text === this.detail?.input;
    this.focusGrid();
    if (unchanged) return;
    const areas = fill ? this.selection.areas : [];
    const { sheet, row, col, text } = draft;
    const cells = [{ row, col, text }];
    void this.apply({ do: 'input', sheet, cells }, (message) => {
      feedback.toast(message, 'error');
      this.activate(sheet);
      this.select({ r1: row, c1: col, r2: row, c2: col });
      this.reveal(row, col);
      this.draft = { ...draft, quick: false };
    }).then((done) => {
      if (!done || !fill) return;
      const from = { r1: row, c1: col, r2: row, c2: col };
      for (const area of areas) {
        void this.apply({
          do: 'paste',
          sheet,
          row: area.r1,
          col: area.c1,
          fromSheet: sheet,
          from,
          mode: 'formulas',
          cut: false,
          into: area,
        });
      }
    });
  }

  /** Whether a click on a cell should put its reference into the formula. */
  pointable(): { start: number; end: number } | null {
    const field = this.field();
    if (!this.draft?.text.startsWith('=') || !field) return null;
    const { text } = this.draft;
    const start = field.selectionStart;
    if (this.#pointed && this.#pointed.end === start && this.#pointed.text === text) return this.#pointed;
    return /[=(,+\-*/^&<>:;]\s*$/.test(text.slice(0, start)) ? { start, end: field.selectionEnd } : null;
  }
  #pointed: { start: number; end: number; text: string } | null = null;

  point(area: Area, place: { start: number; end: number }) {
    if (!this.draft) return;
    const sheet = this.index === this.draft.sheet ? '' : `${quoteSheet(this.sheet.name)}!`;
    const name = sheet + areaName(expand(area, this.sheet.merges));
    const text = this.draft.text.slice(0, place.start) + name + this.draft.text.slice(place.end);
    const end = place.start + name.length;
    this.draft = { ...this.draft, text };
    this.#pointed = { start: place.start, end, text };
    requestAnimationFrame(() => {
      const field = this.field();
      field?.focus();
      field?.setSelectionRange(end, end);
    });
    return this.#pointed;
  }

  /** Starts a formula, or adds a function to the one being typed. */
  async insertFunction(name: string) {
    const field = this.field();
    if (this.draft && field) {
      const { selectionStart: start, selectionEnd: end } = field;
      const { text } = this.draft;
      const lead = text ? '' : '=';
      this.type(`${text.slice(0, start)}${lead}${name}(${text.slice(end)}`);
      const caret = start + lead.length + name.length + 1;
      requestAnimationFrame(() => {
        this.field()?.focus();
        this.field()?.setSelectionRange(caret, caret);
      });
    } else {
      await this.edit(`=${name}(`);
      if (this.draft) this.draft = { ...this.draft, quick: false };
      this.focusGrid();
    }
  }

  /** Puts a sum under or beside numbers. */
  async total(name: string) {
    this.commit();
    await this.settled();
    const { area, index: sheet } = this;
    const formula = (a: Area) => `=${name}(${areaName(a)})`;
    if (!isCell(area) && area.r2 < MAX_ROWS - 1 && area.c2 < MAX_COLS - 1) {
      const single = area.r1 === area.r2;
      const cells = single
        ? [{ row: area.r1, col: area.c2 + 1, text: formula(area) }]
        : Array.from({ length: Math.min(area.c2 - area.c1 + 1, 1000) }, (_, i) => ({
            row: area.r2 + 1,
            col: area.c1 + i,
            text: formula({ ...area, c1: area.c1 + i, c2: area.c1 + i }),
          }));
      if (await this.apply({ do: 'input', sheet, cells })) this.goTo(cells[0].row, cells[0].col);
      return;
    }
    // Numbers directly above, otherwise directly to the left.
    const { row, col } = this.selection;
    const numbers = async (down: boolean): Promise<Area | null> => {
      const reach = down
        ? { r1: Math.max(0, row - 1000), c1: col, r2: row - 1, c2: col }
        : { r1: row, c1: Math.max(0, col - 200), r2: row, c2: col - 1 };
      if (reach.r2 < 0 || reach.c2 < 0) return null;
      const found = (await this.cells.read(reach)).filter((c) => c.a === 'r').map((c) => (down ? c.r : c.c));
      let first = down ? row : col;
      while (found.includes(first - 1)) first--;
      if (first === (down ? row : col)) return null;
      return down ? { ...reach, r1: first } : { ...reach, c1: first };
    };
    try {
      const found = (await numbers(true)) ?? (await numbers(false));
      if (found) {
        await this.edit(formula(found));
        this.focusGrid();
      } else {
        await this.insertFunction(name);
      }
    } catch (error) {
      this.fail(error);
    }
  }

  // ------------------------------------------------------------ clipboard

  copy = async (cut = false) => {
    if (this.selection.areas.length > 1) {
      feedback.toast('Several separate ranges cannot be copied at once.', 'info');
      return;
    }
    const { area, index: sheet } = this;
    try {
      await this.settled();
      const text = await ipc.sheetText(this.tab.id, sheet, area);
      await navigator.clipboard.writeText(text);
      clipboard.clip = { doc: this.tab.id, sheet, area, cut, text: lines(text) };
    } catch (error) {
      this.fail(error);
    }
  };

  /** Pastes text from the system clipboard, or our own cells if they are still what it holds. */
  async paste(text: string | null, mode: 'all' | 'values' | 'formats' | 'formulas' = 'all') {
    try {
      text ??= await navigator.clipboard.readText();
    } catch {
      feedback.toast('Windows did not allow reading the clipboard. Press Ctrl+V instead.', 'error');
      return;
    }
    const clip = clipboard.clip;
    const { area, selection } = this;
    const { r1: row, c1: col } = area;
    const sheet = this.index;
    let done: Applied | null;
    if (clip && clip.doc === this.tab.id && lines(text) === clip.text) {
      const { cut } = clip;
      done = await this.apply({
        do: 'paste',
        sheet,
        row,
        col,
        fromSheet: clip.sheet,
        from: clip.area,
        mode: cut ? 'all' : mode,
        cut,
        into: area,
      });
      if (cut) clipboard.clip = null;
    } else {
      if (!text) return;
      done = await this.apply({ do: 'pasteText', sheet, row, col, text: lines(text) });
    }
    // Someone who has moved on meanwhile stays where they are.
    if (done?.select && this.selection === selection) this.select(done.select);
  }

  /** Copies the first row down or the first column right. */
  fillInto(down: boolean) {
    const { area } = this;
    const from = down ? { ...area, r2: area.r1 } : { ...area, c2: area.c1 };
    if (same(from, area)) return;
    void this.apply({
      do: 'paste',
      sheet: this.index,
      row: area.r1,
      col: area.c1,
      fromSheet: this.index,
      from,
      mode: 'all',
      cut: false,
      into: area,
    });
  }

  // ------------------------------------------------------------ names, printing, commands

  /** What the name box shows. */
  readonly where = $derived.by(() => {
    const { area, selection } = this;
    const merged = this.sheet.merges.some((m) => same(m, area));
    return isCell(area) || merged ? cellName(selection.row, selection.col) : areaName(area);
  });

  visit(text: string): boolean {
    const area = parseArea(text);
    if (area) {
      this.select(area);
      this.reveal(area.r1, area.c1);
    }
    return Boolean(area);
  }

  /** The selection as charts and formulas on other sheets refer to it. */
  reference = (area: Area) => `${quoteSheet(this.sheet.name)}!${absoluteName(area)}`;

  async preparePrint(root: HTMLElement): Promise<PageSize> {
    this.commit();
    await this.settled();
    return renderPrint(root, this);
  }

  commands(): Command[] {
    const command = (id: string, title: string, run: () => void, shortcut?: string): Command => ({
      id: `sheet-${id}`,
      title,
      group: 'Sheets',
      shortcut,
      run,
    });
    return [
      command('find', 'Find', () => ((this.findOpen = true), (this.replaceOpen = false)), 'Ctrl+F'),
      command(
        'replace',
        'Find and replace',
        () => ((this.findOpen = true), (this.replaceOpen = true)),
        'Ctrl+H',
      ),
      command('undo', 'Undo', this.undo, 'Ctrl+Z'),
      command('redo', 'Redo', this.redo, 'Ctrl+Y'),
      command('bold', 'Bold', () => this.toggle('bold'), 'Ctrl+B'),
      command('italic', 'Italic', () => this.toggle('italic'), 'Ctrl+I'),
      command('underline', 'Underline', () => this.toggle('underline'), 'Ctrl+U'),
      command('sum', 'Add a sum', () => void this.total('SUM'), 'Alt+='),
      command('function', 'Insert a function', () => (this.dialog = 'function'), 'Shift+F3'),
      command('chart', 'Insert a chart', () => void this.addChart('column')),
      command('asc', 'Sort smallest first', () => void this.sort(false)),
      command('desc', 'Sort largest first', () => void this.sort(true)),
      command('filter', 'Filter', () => void this.toggleFilter(), 'Ctrl+Shift+L'),
      command('insert-row', 'Insert rows', () => this.insert(true)),
      command('insert-col', 'Insert columns', () => this.insert(false)),
      command('delete-row', 'Delete rows', () => this.remove(true)),
      command('delete-col', 'Delete columns', () => this.remove(false)),
      command('merge', 'Merge or unmerge cells', () => this.merge()),
      command('format', 'Number format', () => (this.dialog = 'format'), 'Ctrl+1'),
      command('add', 'Add a sheet', () => void this.apply({ do: 'addSheet' }), 'Shift+F11'),
      command('page', 'Page setup', () => (this.dialog = 'page')),
      command('next', 'Next sheet', () => this.stepSheet(1), 'Ctrl+PageDown'),
      command('previous', 'Previous sheet', () => this.stepSheet(-1), 'Ctrl+PageUp'),
    ];
  }
}

export const EMU = 9525;

export const PLAIN: CellStyle = {
  font: 'Calibri',
  size: 11,
  bold: false,
  italic: false,
  underline: false,
  strike: false,
  color: null,
  fill: null,
  align: null,
  valign: 'bottom',
  wrap: false,
  indent: 0,
  borders: [null, null, null, null],
  format: 'General',
};

export async function create(tab: Tab, opened: Opened, template?: string): Promise<SheetEditor> {
  let info = opened.content as BookInfo;
  if (template) {
    const { templateEdits } = await import('./templates');
    info = await ipc.sheetSetup(tab.id, templateEdits(template));
  }
  const editor = new SheetEditor(tab, info);
  void editor.loadCharts();
  return editor;
}

export type { SheetInfo };
