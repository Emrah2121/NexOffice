import { asError, ipc } from '$lib/ipc';
import { feedback } from '$lib/feedback.svelte';
import { MAX_COLS, MAX_ROWS } from './address';
import type { Area, CellStyle, CellView, CellWindow } from './types';

const ROWS = 64;
const COLS = 16;
const KEEP = 160;

interface Tile {
  epoch: number;
  cells: Map<number, CellView>;
  colStyles: CellWindow['colStyles'];
  rowStyles: Map<number, number>;
}

/** Keeps the cells around the visible part. Everything else stays in the Rust core. */
export class Cells {
  readonly doc: string;
  styles: CellStyle[] = [];
  /** Called when new cells arrived. */
  onload: () => void = () => {};
  #sheet: () => number;
  #tiles = new Map<number, Tile>();
  #epoch = 0;
  #busy = false;
  #wanted: number[] = [];

  constructor(doc: string, sheet: () => number) {
    this.doc = doc;
    this.#sheet = sheet;
  }

  /** The cells changed. The old ones stay visible until the new ones arrive. */
  stale() {
    this.#epoch++;
    this.onload();
  }

  reset() {
    this.#epoch++;
    this.#tiles.clear();
    this.onload();
  }

  #tile(row: number, col: number): Tile | undefined {
    return this.#tiles.get(Math.floor(row / ROWS) * 1024 + Math.floor(col / COLS));
  }

  get(row: number, col: number): CellView | undefined {
    return this.#tile(row, col)?.cells.get(row * MAX_COLS + col);
  }

  /** Index of the style of any cell, also an empty one. */
  styleAt(row: number, col: number): number {
    const tile = this.#tile(row, col);
    if (!tile) return 0;
    const cell = tile.cells.get(row * MAX_COLS + col);
    if (cell) return cell.s;
    const line = tile.rowStyles.get(row);
    if (line !== undefined) return line;
    return tile.colStyles.find(([first, last]) => col >= first && col <= last)?.[2] ?? 0;
  }

  /** Makes sure the areas are loaded, and fetches what is missing or out of date. */
  need(areas: Area[]) {
    const keys = new Set<number>();
    for (const a of areas) {
      for (let r = Math.floor(a.r1 / ROWS); r <= Math.floor(a.r2 / ROWS); r++) {
        for (let c = Math.floor(a.c1 / COLS); c <= Math.floor(a.c2 / COLS); c++) keys.add(r * 1024 + c);
      }
    }
    this.#wanted = [...keys].filter((k) => this.#tiles.get(k)?.epoch !== this.#epoch);
    if (this.#wanted.length && !this.#busy) void this.#load();
    if (this.#tiles.size > KEEP) {
      for (const key of this.#tiles.keys()) {
        if (!keys.has(key)) this.#tiles.delete(key);
        if (this.#tiles.size <= KEEP / 2) break;
      }
    }
  }

  async #load() {
    this.#busy = true;
    const keys = this.#wanted.slice(0, 60);
    const epoch = this.#epoch;
    const sheet = this.#sheet();
    const areas = keys.map((key) => {
      const [r, c] = [Math.floor(key / 1024) * ROWS, (key % 1024) * COLS];
      return { r1: r, c1: c, r2: Math.min(r + ROWS, MAX_ROWS) - 1, c2: Math.min(c + COLS, MAX_COLS) - 1 };
    });
    try {
      const windows = await ipc.sheetWindow(this.doc, sheet, areas, this.styles.length);
      windows.forEach((window, i) => {
        this.#take(window);
        if (sheet !== this.#sheet()) return;
        const cells = new Map(window.cells.map((c) => [c.r * MAX_COLS + c.c, c]));
        this.#tiles.set(keys[i], {
          epoch,
          cells,
          colStyles: window.colStyles,
          rowStyles: new Map(window.rowStyles),
        });
      });
    } catch (error) {
      this.#wanted = [];
      if (asError(error).code !== 'closed') feedback.toast(asError(error).message, 'error');
      return;
    } finally {
      this.#busy = false;
    }
    // Drawing asks again for anything that is still missing.
    this.onload();
  }

  /** Reads cells once, for a decision about them. */
  async read(area: Area): Promise<CellView[]> {
    const [window] = await ipc.sheetWindow(this.doc, this.#sheet(), [area], this.styles.length);
    this.#take(window);
    return window.cells;
  }

  #take(window: CellWindow) {
    window.styles.forEach((style, i) => (this.styles[window.stylesFrom + i] = style));
  }
}
