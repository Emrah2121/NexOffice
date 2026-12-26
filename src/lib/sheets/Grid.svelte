<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { feedback } from '$lib/feedback.svelte';
  import { comboOf } from '$lib/shortcuts';
  import { settings } from '$lib/settings.svelte';
  import {
    cellName,
    contains,
    expand,
    isCell,
    MAX_COLS,
    MAX_ROWS,
    normal,
    referencesIn,
    same,
    touches,
  } from './address';
  import { clipboard, PLAIN, type SheetEditor } from './editor.svelte';
  import { nextZoom } from '$lib/ui/zoom';
  import FilterPanel from './FilterPanel.svelte';
  import { cellMenu, headerMenu } from './menus';
  import Objects from './Objects.svelte';
  import { filterButton, fontOf, HEADER, layout, paint, PICK_COLORS, type Theme } from './paint';
  import Scrollbar from './Scrollbar.svelte';
  import type { Area } from './types';

  let { editor }: { editor: SheetEditor } = $props();
  let holder: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let field: HTMLTextAreaElement;
  let width = $state(0);
  let height = $state(0);
  let loaded = $state(0);
  let filling = $state.raw<Area | null>(null);
  let guide = $state.raw<{ rows: boolean; at: number } | null>(null);
  let cursor = $state('cell');
  let filterAt = $state.raw<{ col: number; x: number; y: number } | null>(null);
  let filterAnchor = $state<HTMLElement>();
  let theme = $state.raw<Theme | null>(null);
  let pending = 0;

  const draft = $derived(editor.draft?.sheet === editor.index ? editor.draft : null);
  const picked = $derived(
    editor.draft && editor.draft.sheet === editor.index
      ? referencesIn(editor.draft.text).map((r, i) => ({
          area: r.area,
          color: PICK_COLORS[i % PICK_COLORS.length],
        }))
      : [],
  );
  const scene = $derived({
    sheet: editor.sheet,
    cols: editor.cols,
    rows: editor.rows,
    cells: editor.cells,
    scroll: editor.scroll,
    zoom: editor.zoom,
    width,
    height,
    ratio: devicePixelRatio,
    areas: editor.selection.areas,
    active: editor.selection,
    copied:
      clipboard.clip?.doc === editor.tab.id && clipboard.clip.sheet === editor.index
        ? clipboard.clip.area
        : null,
    picked,
    filling,
    editing: draft !== null,
  });
  const place = $derived(layout(scene));

  function readTheme(): Theme {
    const css = getComputedStyle(holder);
    const get = (name: string) => css.getPropertyValue(name).trim();
    return {
      header: get('--surface-2'),
      headerOn: get('--pressed'),
      headerText: get('--text-2'),
      headerTextOn: get('--text'),
      line: get('--border'),
      accent: '#15803d',
      background: get('--bg'),
    };
  }

  $effect(() => {
    void settings.dark;
    // The new colours apply after the theme attribute has changed.
    void tick().then(() => (theme = readTheme()));
  });

  $effect(() => {
    // Everything that is drawn is read here, so any change draws again.
    void loaded;
    const now = scene;
    const colors = theme;
    if (!colors || !width || !height) return;
    cancelAnimationFrame(pending);
    pending = requestAnimationFrame(() => {
      const ratio = devicePixelRatio;
      const [w, h] = [Math.round(width * ratio), Math.round(height * ratio)];
      if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h];
      const ctx = canvas.getContext('2d', { alpha: false });
      if (ctx) paint(ctx, { ...now, ratio, theme: colors });
    });
  });

  $effect(() => {
    editor.size = { width: Math.max(0, width - place.left), height: Math.max(0, height - HEADER) };
  });

  onMount(() => {
    editor.cells.onload = () => loaded++;
    editor.focusGrid = () => field?.focus({ preventScroll: true });
    const own = () => field;
    editor.field = own;
    field.focus({ preventScroll: true });
    const redraw = matchMedia(`(resolution: ${devicePixelRatio}dppx)`);
    const again = () => loaded++;
    redraw.addEventListener('change', again);
    return () => {
      cancelAnimationFrame(pending);
      redraw.removeEventListener('change', again);
      editor.commit();
      editor.cells.onload = () => {};
      editor.focusGrid = () => {};
    };
  });

  // ---------------------------------------------------------------- the open cell

  const home = $derived(
    draft
      ? expand({ r1: draft.row, c1: draft.col, r2: draft.row, c2: draft.col }, editor.sheet.merges)
      : {
          r1: editor.selection.row,
          c1: editor.selection.col,
          r2: editor.selection.row,
          c2: editor.selection.col,
        },
  );
  const style = $derived.by(() => {
    void loaded;
    return editor.cells.styles[editor.cells.styleAt(home.r1, home.c1)] ?? PLAIN;
  });
  const box = $derived.by(() => {
    const [x, y] = [place.x(home.c1), place.y(home.r1)];
    const w = (editor.cols.offset(home.c2 + 1) - editor.cols.offset(home.c1)) * editor.zoom;
    const h = (editor.rows.offset(home.r2 + 1) - editor.rows.offset(home.r1)) * editor.zoom;
    return { x, y, w, h };
  });
  const measure = document.createElement('canvas').getContext('2d');
  /** The open cell grows with its text, up to the edge of the window. */
  const open = $derived.by(() => {
    if (!draft || !measure) return { w: box.w, h: box.h };
    measure.font = fontOf(style, editor.zoom);
    const lines = draft.text.split('\n');
    const widest = Math.max(...lines.map((l) => measure.measureText(l).width));
    const room = Math.max(box.w, width - box.x - 20);
    const w = style.wrap ? box.w : Math.min(room, Math.max(box.w, widest + 14 * editor.zoom));
    const line = ((style.size * 4) / 3) * editor.zoom * 1.3;
    const count = lines.reduce(
      (sum, l) => sum + Math.max(1, Math.ceil((measure.measureText(l).width * 1.05) / Math.max(1, w - 8))),
      0,
    );
    return { w, h: Math.min(Math.max(box.h, count * line + 3), Math.max(box.h, height - box.y - 10)) };
  });

  $effect(() => {
    if (!field) return;
    const text = draft?.text ?? '';
    if (field.value !== text) field.value = text;
    if (draft && !draft.bar) {
      editor.field = () => field;
      if (document.activeElement !== field) {
        field.focus({ preventScroll: true });
        field.setSelectionRange(text.length, text.length);
      }
    }
  });

  function oninput() {
    const { value } = field;
    if (editor.draft) editor.type(value);
    else if (value) void editor.edit(value);
  }

  // ---------------------------------------------------------------- keyboard

  function onkeydown(event: KeyboardEvent) {
    if (event.isComposing) return;
    const { key, shiftKey: shift, ctrlKey: ctrl, altKey: alt } = event;
    const combo = comboOf(event);
    const open = editor.draft;
    const take = () => {
      event.preventDefault();
      event.stopPropagation();
    };
    if (open) {
      if (key === 'Escape') {
        take();
        editor.cancel();
      } else if (key === 'Enter' && alt) {
        take();
        field.setRangeText('\n', field.selectionStart, field.selectionEnd, 'end');
        editor.type(field.value);
      } else if (key === 'Enter') {
        take();
        editor.commit(ctrl);
        if (!ctrl) editor.advance(shift ? -1 : 1, 0);
      } else if (key === 'Tab') {
        editor.commit();
        // Ctrl+Tab goes on to the next document.
        if (ctrl) return;
        take();
        editor.advance(0, shift ? -1 : 1);
      } else if (key === 'F2') {
        take();
        editor.draft = { ...open, quick: !open.quick };
      } else if (key === 'F4' && open.text.startsWith('=')) {
        take();
        cycleMarks();
      } else if (open.quick && !open.text.startsWith('=') && key.startsWith('Arrow') && !ctrl) {
        take();
        editor.commit();
        arrow(key, false, shift);
      } else if (['Ctrl+B', 'Ctrl+I', 'Ctrl+U', 'Ctrl+Z', 'Ctrl+Y'].includes(combo)) {
        // Undo belongs to the text field while typing; formatting waits.
        event.stopPropagation();
        if (combo !== 'Ctrl+Z' && combo !== 'Ctrl+Y') event.preventDefault();
      }
      return;
    }
    if (key.startsWith('Arrow') && !alt) {
      take();
      arrow(key, ctrl, shift);
      return;
    }
    if (editor.object !== null && (key === 'Delete' || key === 'Backspace')) {
      take();
      void editor.apply({ do: 'deleteObject', sheet: editor.index, id: editor.object });
      editor.object = null;
      return;
    }
    const s = editor.selection;
    const go = (row: number, col: number) => {
      if (shift) {
        editor.extend(row, col);
        editor.reveal(row, col);
      } else {
        editor.goTo(row, col);
      }
    };
    const [usedRows, usedCols] = editor.sheet.used;
    const actions: Record<string, () => void> = {
      Enter: () => editor.advance(1, 0),
      'Shift+Enter': () => editor.advance(-1, 0),
      Tab: () => editor.advance(0, 1),
      'Shift+Tab': () => editor.advance(0, -1),
      F2: () => void editor.edit(),
      Delete: () => editor.clear('contents'),
      Backspace: () => void editor.edit(''),
      Home: () => go(shift ? s.toRow : s.row, editor.cols.next(0, 1)),
      'Shift+Home': () => go(s.toRow, editor.cols.next(0, 1)),
      'Ctrl+Home': () => go(editor.rows.next(0, 1), editor.cols.next(0, 1)),
      'Ctrl+Shift+Home': () => go(0, 0),
      'Ctrl+End': () => go(Math.max(0, usedRows - 1), Math.max(0, usedCols - 1)),
      'Ctrl+Shift+End': () => go(Math.max(0, usedRows - 1), Math.max(0, usedCols - 1)),
      PageDown: () => editor.page(1, false),
      'Shift+PageDown': () => editor.page(1, true),
      PageUp: () => editor.page(-1, false),
      'Shift+PageUp': () => editor.page(-1, true),
      'Ctrl+A': () => void editor.selectAll(),
      'Ctrl+C': () => void editor.copy(),
      'Ctrl+X': () => void editor.copy(true),
      'Ctrl+D': () => editor.fillInto(true),
      'Ctrl+R': () => editor.fillInto(false),
      'Ctrl+ ': () => editor.selectLines(false, editor.area.c1, editor.area.c2),
      'Shift+ ': () => editor.selectLines(true, editor.area.r1, editor.area.r2),
      // Opens the filter of the column, wherever in the list the cell is.
      'Alt+ArrowDown': () => {
        const area = editor.sheet.filter?.area;
        if (!area || s.col < area.c1 || s.col > area.c2) return;
        editor.reveal(area.r1, s.col);
        openFilter(area.r1, s.col);
      },
      'Ctrl+Backspace': () => editor.reveal(s.row, s.col),
      'Ctrl+;': () => void editor.edit(today()),
      'Shift+F10': () => menuAt(box.x + 10, box.y + box.h),
      ContextMenu: () => menuAt(box.x + 10, box.y + box.h),
      Escape: () => {
        clipboard.clip = null;
        editor.object = null;
      },
    };
    const action = actions[combo];
    if (action) {
      take();
      action();
    }
  }

  function openFilter(row: number, col: number) {
    filterAt = { col, x: place.x(col), y: place.y(row) + editor.rows.size(row) * editor.zoom };
  }

  const today = () => {
    const d = new Date();
    const two = (n: number) => String(n).padStart(2, '0');
    return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
  };

  function arrow(key: string, jump: boolean, extend: boolean) {
    const down = key === 'ArrowDown' ? 1 : key === 'ArrowUp' ? -1 : 0;
    const right = key === 'ArrowRight' ? 1 : key === 'ArrowLeft' ? -1 : 0;
    if (jump) void editor.jump(down, right, extend);
    else editor.move(down, right, extend);
  }

  /** F4: A1, $A$1, A$1, $A1. */
  function cycleMarks() {
    const caret = field.selectionStart;
    const found = referencesIn(field.value).find((r) => caret >= r.start && caret <= r.end);
    if (!found) return;
    const old = field.value.slice(found.start, found.end);
    const next = old.replace(/(\$?)([A-Z]+)(\$?)(\d+)/gi, (_, a, col, b, row) =>
      a && b ? `${col}$${row}` : b ? `$${col}${row}` : a ? `${col}${row}` : `$${col}$${row}`,
    );
    field.setRangeText(next, found.start, found.end, 'end');
    editor.type(field.value);
  }

  // ---------------------------------------------------------------- pointer

  interface Hit {
    zone: 'corner' | 'col' | 'row' | 'cell' | 'fill' | 'filter' | 'colEdge' | 'rowEdge';
    row: number;
    col: number;
  }

  function cellAt(x: number, y: number) {
    const px = (x - place.left) / editor.zoom;
    const py = (y - place.top) / editor.zoom;
    const inX = x < place.splitX ? px : px + editor.scroll.x;
    const inY = y < place.splitY ? py : py + editor.scroll.y;
    return { row: editor.rows.at(Math.max(0, inY)), col: editor.cols.at(Math.max(0, inX)) };
  }

  function hit(x: number, y: number): Hit {
    const { row, col } = cellAt(x, y);
    if (x < place.left && y < place.top) return { zone: 'corner', row, col };
    /** The line whose far edge is near, looking past hidden ones. */
    const near = (rows: boolean) => {
      const axis = rows ? editor.rows : editor.cols;
      const [pointer, index] = rows ? [y, row] : [x, col];
      const start = rows ? place.y(index) : place.x(index);
      if (pointer - start < 4 && index > 0) return index - 1;
      return start + axis.size(index) * editor.zoom - pointer < 5 ? index : -1;
    };
    if (y < place.top) {
      const edge = near(false);
      return edge >= 0 ? { zone: 'colEdge', row, col: edge } : { zone: 'col', row, col };
    }
    if (x < place.left) {
      const edge = near(true);
      return edge >= 0 ? { zone: 'rowEdge', row: edge, col } : { zone: 'row', row, col };
    }
    const { filter } = editor.sheet;
    if (filter && row === filter.area.r1 && col >= filter.area.c1 && col <= filter.area.c2) {
      const cell = {
        x: place.x(col),
        y: place.y(row),
        w: editor.cols.size(col) * editor.zoom,
        h: editor.rows.size(row) * editor.zoom,
      };
      const button = filterButton(cell);
      if (button && x >= button.x && x <= button.x + button.w && y >= button.y && y <= button.y + button.h)
        return { zone: 'filter', row, col };
    }
    const { area } = editor;
    if (
      editor.selection.areas.length === 1 &&
      !editor.draft &&
      area.r2 < MAX_ROWS - 1 &&
      area.c2 < MAX_COLS - 1
    ) {
      const right = place.x(area.c2) + editor.cols.size(area.c2) * editor.zoom;
      const bottom = place.y(area.r2) + editor.rows.size(area.r2) * editor.zoom;
      if (Math.abs(x - right) < 6 && Math.abs(y - bottom) < 6) return { zone: 'fill', row, col };
    }
    return { zone: 'cell', row, col };
  }

  const CURSORS: Record<Hit['zone'], string> = {
    corner: 'default',
    col: 's-resize',
    row: 'e-resize',
    cell: 'cell',
    fill: 'crosshair',
    filter: 'pointer',
    colEdge: 'col-resize',
    rowEdge: 'row-resize',
  };

  const pointOf = (event: MouseEvent) => {
    const r = canvas.getBoundingClientRect();
    return { x: event.clientX - r.left, y: event.clientY - r.top };
  };

  /** Follows the pointer until it is released, scrolling when it leaves the cells. */
  function drag(
    event: PointerEvent,
    move: (x: number, y: number) => void,
    done?: () => void,
    scrolls = true,
  ) {
    let last = pointOf(event);
    let frame = 0;
    const step = () => {
      const { x, y } = last;
      const by = (v: number, low: number, high: number) => (v < low ? v - low : v > high ? v - high : 0);
      // Only the part that scrolls moves; starting in the frozen part does not jump.
      const dx = by(x, place.left, width);
      const dy = by(y, place.top, height);
      if (dx || dy) {
        editor.scrollTo(editor.scroll.x + dx * 0.5, editor.scroll.y + dy * 0.5);
        move(x, y);
      }
      frame = requestAnimationFrame(step);
    };
    if (scrolls) frame = requestAnimationFrame(step);
    canvas.setPointerCapture(event.pointerId);
    const onmove = (e: PointerEvent) => {
      last = pointOf(e);
      move(last.x, last.y);
    };
    canvas.addEventListener('pointermove', onmove);
    canvas.addEventListener(
      'lostpointercapture',
      () => {
        cancelAnimationFrame(frame);
        canvas.removeEventListener('pointermove', onmove);
        done?.();
      },
      { once: true },
    );
  }

  const inside = (x: number, y: number) =>
    cellAt(Math.max(place.left, Math.min(width - 1, x)), Math.max(place.top, Math.min(height - 1, y)));

  function onpointerdown(event: PointerEvent) {
    const { x, y } = pointOf(event);
    const at = hit(x, y);
    event.preventDefault();
    if (event.button === 2) {
      const covered = editor.selection.areas.some((a) => contains(a, at.row, at.col));
      if (at.zone === 'col' && !(covered && editor.area.r2 === MAX_ROWS - 1))
        editor.selectLines(false, at.col, at.col);
      else if (at.zone === 'row' && !(covered && editor.area.c2 === MAX_COLS - 1))
        editor.selectLines(true, at.row, at.row);
      else if (at.zone === 'cell' && !covered) editor.goTo(at.row, at.col);
      return;
    }
    if (event.button !== 0) return;
    // A click while a formula waits for a value adds the reference.
    let spot = at.zone === 'cell' || at.zone === 'fill' || at.zone === 'filter' ? editor.pointable() : null;
    if (spot) {
      const start = { row: at.row, col: at.col };
      const put = (row: number, col: number) => {
        if (spot) spot = editor.point(normal(start.row, start.col, row, col), spot) ?? null;
      };
      put(at.row, at.col);
      let seen = `${at.row},${at.col}`;
      drag(event, (px, py) => {
        const cell = inside(px, py);
        if (`${cell.row},${cell.col}` === seen) return;
        seen = `${cell.row},${cell.col}`;
        put(cell.row, cell.col);
      });
      return;
    }
    if (editor.draft) editor.commit();
    field.focus({ preventScroll: true });
    const add = event.ctrlKey;
    if (at.zone === 'corner') {
      editor.select(normal(0, 0, MAX_ROWS - 1, MAX_COLS - 1));
    } else if (at.zone === 'filter') {
      openFilter(at.row, at.col);
    } else if (at.zone === 'colEdge' || at.zone === 'rowEdge') {
      resizeFrom(event, at.zone === 'rowEdge', at.zone === 'rowEdge' ? at.row : at.col);
    } else if (at.zone === 'col' || at.zone === 'row') {
      const rows = at.zone === 'row';
      const from = event.shiftKey
        ? rows
          ? editor.selection.row
          : editor.selection.col
        : rows
          ? at.row
          : at.col;
      let seen = rows ? at.row : at.col;
      editor.selectLines(rows, from, seen, add);
      drag(event, (px, py) => {
        const cell = inside(px, py);
        const now = rows ? cell.row : cell.col;
        if (now !== seen) editor.selectLines(rows, from, (seen = now));
      });
    } else if (at.zone === 'fill') {
      fillFrom(event);
    } else {
      if (event.shiftKey) editor.extend(at.row, at.col);
      else editor.select({ r1: at.row, c1: at.col, r2: at.row, c2: at.col }, add);
      let seen = `${at.row},${at.col}`;
      drag(event, (px, py) => {
        const cell = inside(px, py);
        if (`${cell.row},${cell.col}` === seen) return;
        seen = `${cell.row},${cell.col}`;
        editor.extend(cell.row, cell.col);
      });
    }
  }

  function fillFrom(event: PointerEvent) {
    const from = editor.area;
    drag(
      event,
      (px, py) => {
        const { row, col } = inside(px, py);
        // Filling goes one way at a time: the one the pointer went further.
        const down = Math.max(row - from.r2, from.r1 - row, 0);
        const across = Math.max(col - from.c2, from.c1 - col, 0);
        if (!down && !across) filling = null;
        else if (down >= across)
          filling = { ...from, r1: Math.min(from.r1, row), r2: Math.max(from.r2, row) };
        else filling = { ...from, c1: Math.min(from.c1, col), c2: Math.max(from.c2, col) };
      },
      () => {
        const to = filling;
        filling = null;
        if (!to || same(to, from)) return;
        void editor.apply({ do: 'fill', sheet: editor.index, from, to }).then((done) => {
          if (done) editor.select(to);
        });
      },
    );
  }

  function resizeFrom(event: PointerEvent, rows: boolean, index: number) {
    const start = rows ? place.y(index) : place.x(index);
    const first = rows ? event.clientY : event.clientX;
    const before = (rows ? editor.rows : editor.cols).size(index);
    let size = before;
    const offset = (rows ? pointOf(event).y : pointOf(event).x) - start - before * editor.zoom;
    drag(
      event,
      (x, y) => {
        size = Math.round(Math.max(0, ((rows ? y : x) - start - offset) / editor.zoom));
        size = Math.min(size, rows ? 545 : 1785);
        guide = { rows, at: start + size * editor.zoom };
      },
      () => {
        guide = null;
        if (size === before) return;
        const [a, b] = chosen(rows, index);
        if (size === 0)
          void editor.apply({ do: 'hide', sheet: editor.index, rows, first: a, last: b, hidden: true });
        else editor.resize(rows, a, b, size);
      },
      false,
    );
    void first;
  }

  /** All selected lines are sized together. */
  function chosen(rows: boolean, index: number): [number, number] {
    const { area } = editor;
    const whole = rows ? area.c2 - area.c1 === MAX_COLS - 1 : area.r2 - area.r1 === MAX_ROWS - 1;
    const [a, b] = rows ? [area.r1, area.r2] : [area.c1, area.c2];
    return whole && index >= a && index <= b ? [a, b] : [index, index];
  }

  async function ondblclick(event: MouseEvent) {
    const { x, y } = pointOf(event);
    const at = hit(x, y);
    if (at.zone === 'colEdge') await autofit(at.col);
    else if (at.zone === 'rowEdge') editor.resize(true, ...chosen(true, at.row), null);
    else if (at.zone === 'fill') await fillDown();
    else if (at.zone === 'cell' && !editor.pointable()) await editor.edit();
  }

  /** Fits columns to their widest text. */
  async function autofit(col: number) {
    const [first, last] = chosen(false, col);
    const rows = Math.min(editor.sheet.used[0], 20_000);
    if (!measure || !rows) return;
    try {
      for (let c = first; c <= Math.min(last, first + 200); c++) {
        let widest = 0;
        for (let r = 0; r < rows; r += 5000) {
          const cells = await editor.cells.read({ r1: r, c1: c, r2: Math.min(rows, r + 5000) - 1, c2: c });
          for (const cell of cells) {
            const s = editor.cells.styles[cell.s] ?? PLAIN;
            if (!cell.t || editor.sheet.merges.some((m) => contains(m, cell.r, c))) continue;
            measure.font = fontOf(s, 1);
            for (const line of cell.t.split('\n')) {
              widest = Math.max(widest, measure.measureText(line).width + s.indent * 9);
            }
          }
        }
        if (widest) editor.resize(false, c, c, Math.min(1785, Math.ceil(widest) + 9));
      }
    } catch (error) {
      editor.fail(error);
    }
  }

  /** Double-click on the handle fills down as far as the column beside it goes. */
  async function fillDown() {
    const from = editor.area;
    const side = from.c1 > 0 ? from.c1 - 1 : from.c2 + 1;
    const cells = await editor.cells.read({
      r1: from.r2 + 1,
      c1: side,
      r2: Math.min(MAX_ROWS - 1, from.r2 + 50_000),
      c2: side,
    });
    let last = from.r2;
    for (const cell of cells) {
      if (cell.r !== last + 1 || !cell.t) break;
      last = cell.r;
    }
    if (last === from.r2) return;
    const to = { ...from, r2: last };
    if (await editor.apply({ do: 'fill', sheet: editor.index, from, to })) editor.select(to);
  }

  function menuAt(x: number, y: number) {
    const box = canvas.getBoundingClientRect();
    const { area } = editor;
    const rows = area.c2 - area.c1 === MAX_COLS - 1;
    const cols = area.r2 - area.r1 === MAX_ROWS - 1;
    feedback.menu = {
      x: box.left + x,
      y: box.top + y,
      items: rows !== cols ? headerMenu(editor, rows) : cellMenu(editor),
    };
  }

  function onwheel(event: WheelEvent) {
    event.preventDefault();
    if (event.ctrlKey) {
      const { x, y } = pointOf(event);
      // What is under the pointer stays there, except in the frozen part, which never scrolls.
      const [dx, dy] = [x < place.splitX ? 0 : x - place.left, y < place.splitY ? 0 : y - place.top];
      const old = editor.zoom;
      editor.zoom = nextZoom(event, old);
      const less = 1 / old - 1 / editor.zoom;
      editor.scrollTo(editor.scroll.x + dx * less, editor.scroll.y + dy * less);
      return;
    }
    const unit = event.deltaMode === 1 ? 20 : 1;
    const [dx, dy] = event.shiftKey ? [event.deltaY, 0] : [event.deltaX, event.deltaY];
    editor.scrollTo(editor.scroll.x + (dx * unit) / editor.zoom, editor.scroll.y + (dy * unit) / editor.zoom);
  }

  const activeText = $derived.by(() => {
    void loaded;
    return editor.cells.get(editor.selection.row, editor.selection.col)?.t ?? '';
  });
  const spoken = $derived(
    `${isCell(editor.area) ? cellName(editor.selection.row, editor.selection.col) : editor.where} ${activeText || 'empty'}`,
  );
  const visible = $derived(
    editor.sheet.objects.filter((o) =>
      place.rowRuns.some(([r1, r2]) =>
        place.colRuns.some(([c1, c2]) =>
          touches({ r1: o.from.row, c1: o.from.col, r2: o.to.row, c2: o.to.col }, { r1, c1, r2, c2 }),
        ),
      ),
    ),
  );
</script>

<div class="grid">
  <div class="cells" bind:this={holder} bind:clientWidth={width} bind:clientHeight={height} {onwheel}>
    <!-- The text field below handles the keyboard and announces the active cell. -->
    <canvas
      bind:this={canvas}
      style:cursor
      aria-hidden="true"
      {onpointerdown}
      {ondblclick}
      onpointermove={(e) => {
        const { x, y } = pointOf(e);
        if (!e.buttons) cursor = CURSORS[hit(x, y).zone];
      }}
      oncontextmenu={(e) => {
        e.preventDefault();
        const { x, y } = pointOf(e);
        menuAt(x, y);
      }}
    ></canvas>
    <Objects {editor} {place} objects={visible} {width} {height} />
    <textarea
      bind:this={field}
      class={{ open: draft && !draft.bar }}
      aria-label="Cell {spoken}"
      autocomplete="off"
      spellcheck="false"
      style:left="{box.x - 1}px"
      style:top="{box.y - 1}px"
      style:width="{(draft ? open.w : 4) + 1}px"
      style:height="{(draft ? open.h : box.h) + 1}px"
      style:font={fontOf(style, editor.zoom)}
      style:line-height="1.3"
      style:color={style.color ?? '#1b1f27'}
      style:background={style.fill ?? '#fff'}
      style:text-align={draft?.text.startsWith('=') || !style.align ? 'left' : style.align}
      style:white-space={style.wrap ? 'pre-wrap' : 'pre'}
      {oninput}
      {onkeydown}
      onpaste={(e) => {
        if (editor.draft) return;
        e.preventDefault();
        void editor.paste(e.clipboardData?.getData('text/plain') ?? '');
      }}
      oncopy={(e) => {
        if (!editor.draft) e.preventDefault();
      }}
      oncut={(e) => {
        if (!editor.draft) e.preventDefault();
      }}></textarea>
    <span class="sr-only" aria-live="polite">{draft ? '' : spoken}</span>
    {#if guide}
      <div
        class={['guide', { rows: guide.rows }]}
        style:left="{guide.rows ? 0 : guide.at}px"
        style:top="{guide.rows ? guide.at : 0}px"
      ></div>
    {/if}
    {#if filterAt}
      <span bind:this={filterAnchor} class="anchor" style:left="{filterAt.x}px" style:top="{filterAt.y}px"
      ></span>
      <FilterPanel
        {editor}
        col={filterAt.col}
        anchor={filterAnchor}
        onclose={() => ((filterAt = null), field.focus())}
      />
    {/if}
  </div>
  <Scrollbar
    vertical
    value={editor.scroll.y}
    view={(height - place.splitY) / editor.zoom}
    total={editor.extent.y}
    onchange={(v) => editor.scrollTo(editor.scroll.x, v)}
  />
</div>

<style>
  .grid {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  .cells {
    position: relative;
    flex: 1;
    min-width: 0;
    overflow: hidden;
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    touch-action: none;
  }
  textarea {
    position: absolute;
    margin: 0;
    padding: 0 3px;
    border: 2px solid var(--sheets);
    outline: 0;
    resize: none;
    overflow: hidden;
    opacity: 0;
    pointer-events: none;
    user-select: text;
  }
  .open {
    z-index: 3;
    opacity: 1;
    pointer-events: auto;
    box-shadow: var(--shadow-2);
  }
  .guide {
    position: absolute;
    width: 1px;
    height: 100%;
    background: var(--sheets);
    pointer-events: none;
  }
  .guide.rows {
    width: 100%;
    height: 1px;
  }
  .anchor {
    position: absolute;
    width: 1px;
    height: 1px;
  }
</style>
