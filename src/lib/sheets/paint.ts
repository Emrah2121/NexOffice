import { columnName, contains, expand, MAX_COLS, MAX_ROWS, touches } from './address';
import type { Axis } from './axis';
import type { Cells } from './cells';
import type { Area, Border, CellStyle, SheetInfo } from './types';

export const HEADER = 22;
/** Space between text and the cell's edge. */
const PAD = 3;

export interface Theme {
  header: string;
  headerOn: string;
  headerText: string;
  headerTextOn: string;
  line: string;
  accent: string;
  background: string;
}

export interface Scene {
  sheet: SheetInfo;
  cols: Axis;
  rows: Axis;
  cells: Cells;
  scroll: { x: number; y: number };
  zoom: number;
  width: number;
  height: number;
  ratio: number;
  areas: Area[];
  active: { row: number; col: number };
  /** Cells copied from this sheet. */
  copied: Area | null;
  /** Ranges of the formula being typed. */
  picked: { area: Area; color: string }[];
  /** Where the fill handle is being dragged. */
  filling: Area | null;
  editing: boolean;
  theme: Theme;
}

export const PICK_COLORS = ['#2563eb', '#c2410c', '#7c3aed', '#0f766e', '#be185d', '#a16207'];

export interface Layout {
  /** Left and top edge of the cells, in CSS pixels. */
  left: number;
  top: number;
  x: (col: number) => number;
  y: (row: number) => number;
  /** Visible lines: frozen ones, then scrolled ones. */
  colRuns: [number, number][];
  rowRuns: [number, number][];
  /** Where the frozen part ends. */
  splitX: number;
  splitY: number;
}

export function layout(scene: Omit<Scene, 'theme'> | Scene): Layout {
  const { sheet, cols, rows, scroll, zoom, width, height, ratio } = scene;
  const [frozenRows, frozenCols] = sheet.freeze;
  const round = (v: number) => Math.round(v * ratio) / ratio;
  const top = HEADER;
  const lastRow = rows.at(rows.offset(frozenRows) + scroll.y + (height - HEADER) / zoom);
  const left = Math.max(32, String(lastRow + 1).length * 7.5 + 14);
  const x = (col: number) => round(left + (cols.offset(col) - (col < frozenCols ? 0 : scroll.x)) * zoom);
  const y = (row: number) => round(top + (rows.offset(row) - (row < frozenRows ? 0 : scroll.y)) * zoom);
  const splitX = round(left + cols.offset(frozenCols) * zoom);
  const splitY = round(top + rows.offset(frozenRows) * zoom);
  const run = (axis: Axis, frozen: number, by: number, room: number): [number, number][] => {
    const out: [number, number][] = [];
    if (frozen) out.push([0, Math.min(frozen - 1, axis.at(room / zoom))]);
    const start = axis.offset(frozen);
    const visible = room / zoom - start;
    if (visible > 0 && frozen < axis.count) out.push([axis.at(start + by), axis.at(start + by + visible)]);
    return out;
  };
  return {
    left,
    top,
    x,
    y,
    splitX,
    splitY,
    colRuns: run(cols, frozenCols, scroll.x, width - left),
    rowRuns: run(rows, frozenRows, scroll.y, height - top),
  };
}

export const fontOf = (style: CellStyle, zoom: number) =>
  `${style.italic ? 'italic ' : ''}${style.bold ? '700 ' : ''}${(style.size * 4 * zoom) / 3}px "${style.font}", Calibri, "Segoe UI", sans-serif`;

/** Breaks text into lines that fit. */
export function wrap(text: string, room: number, measure: (t: string) => number): string[] {
  const out: string[] = [];
  for (const paragraph of text.split('\n')) {
    let line = '';
    for (const word of paragraph.split(/(?<= )/)) {
      if (line && measure((line + word).trimEnd()) > room) {
        out.push(line.trimEnd());
        line = '';
      }
      line += word;
      // A single word that is too long is cut.
      while (line.length > 1 && measure(line.trimEnd()) > room) {
        let cut = line.length - 1;
        while (cut > 1 && measure(line.slice(0, cut)) > room) cut--;
        out.push(line.slice(0, cut));
        line = line.slice(cut);
      }
    }
    out.push(line);
  }
  return out;
}

/** Numbers never run into other cells: they lose decimals first, then become `###`. */
function fitNumber(text: string, general: boolean, room: number, measure: (t: string) => number): string {
  if (measure(text) <= room) return text;
  if (general) {
    const value = Number(text);
    for (let digits = 10; digits > 0 && Number.isFinite(value); digits--) {
      const shorter = String(Number(value.toPrecision(digits)));
      if (Math.abs(value) < 10 ** digits && measure(shorter) <= room) return shorter;
    }
  }
  return '#'.repeat(Math.max(1, Math.floor(room / Math.max(1, measure('#')))));
}

export function paint(ctx: CanvasRenderingContext2D, scene: Scene) {
  const { sheet, cells, width, height, ratio, zoom, theme } = scene;
  const at = layout(scene);
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  ctx.fillStyle = theme.background;
  ctx.fillRect(0, 0, width, height);

  const wanted: Area[] = [];
  for (const [r1, r2] of at.rowRuns) {
    for (const [c1, c2] of at.colRuns) {
      const pane = { r1, c1, r2, c2 };
      // Text can come in from the left.
      wanted.push({ ...pane, c1: Math.max(0, c1 - 16) });
      for (const m of sheet.merges)
        if (touches(m, pane)) wanted.push({ r1: m.r1, c1: m.c1, r2: m.r1, c2: m.c1 });
      drawPane(ctx, scene, at, pane);
    }
  }
  cells.need(wanted);
  drawHeaders(ctx, scene, at);

  // Edges of the frozen part
  ctx.fillStyle = theme.headerText;
  ctx.globalAlpha = 0.55;
  if (sheet.freeze[1]) ctx.fillRect(at.splitX - 1, 0, 1, height);
  if (sheet.freeze[0]) ctx.fillRect(0, at.splitY - 1, width, 1);
  ctx.globalAlpha = 1;
  return { at, zoom };
}

function clipTo(ctx: CanvasRenderingContext2D, scene: Scene, at: Layout, pane: Area) {
  const frozenX = pane.c1 < scene.sheet.freeze[1];
  const frozenY = pane.r1 < scene.sheet.freeze[0];
  const x1 = frozenX ? at.left : at.splitX;
  const y1 = frozenY ? at.top : at.splitY;
  const x2 = Math.min(scene.width, frozenX ? at.splitX : at.x(MAX_COLS));
  const y2 = Math.min(scene.height, frozenY ? at.splitY : at.y(MAX_ROWS));
  ctx.beginPath();
  ctx.rect(x1, y1, Math.max(0, x2 - x1), Math.max(0, y2 - y1));
  ctx.clip();
  return { x1, y1, x2, y2 };
}

function drawPane(ctx: CanvasRenderingContext2D, scene: Scene, at: Layout, pane: Area) {
  const { sheet, cells, rows, cols, zoom } = scene;
  ctx.save();
  const box = clipTo(ctx, scene, at, pane);
  ctx.fillStyle = '#fff';
  ctx.fillRect(box.x1, box.y1, box.x2 - box.x1, box.y2 - box.y1);
  const merges = sheet.merges.filter((m) => touches(m, pane));
  const merged = (row: number, col: number) => merges.find((m) => contains(m, row, col));
  const style = (row: number, col: number) => cells.styles[cells.styleAt(row, col)] as CellStyle | undefined;

  // Every edge in this pane moves with its own scroll position, also of ranges that cross it.
  const round = (v: number) => Math.round(v * scene.ratio) / scene.ratio;
  const [sx, sy] = [
    pane.c1 < sheet.freeze[1] ? 0 : scene.scroll.x,
    pane.r1 < sheet.freeze[0] ? 0 : scene.scroll.y,
  ];
  const X = (col: number) => round(at.left + (cols.offset(col) - sx) * zoom);
  const Y = (row: number) => round(at.top + (rows.offset(row) - sy) * zoom);
  const bounds = (a: Area) => ({
    x: X(a.c1),
    y: Y(a.r1),
    w: X(a.c2 + 1) - X(a.c1),
    h: Y(a.r2 + 1) - Y(a.r1),
  });
  const cellBox = (row: number, col: number) => bounds({ r1: row, c1: col, r2: row, c2: col });

  if (sheet.gridLines) {
    ctx.fillStyle = '#dde1e7';
    for (let c = pane.c1; c <= pane.c2; c++) {
      if (cols.size(c)) ctx.fillRect(X(c + 1) - 1, box.y1, 1, box.y2 - box.y1);
    }
    for (let r = pane.r1; r <= pane.r2; r++) {
      if (rows.size(r)) ctx.fillRect(box.x1, Y(r + 1) - 1, box.x2 - box.x1, 1);
    }
  }

  // Fills cover the grid lines around them.
  for (let r = pane.r1; r <= pane.r2; r++) {
    if (!rows.size(r)) continue;
    for (let c = pane.c1; c <= pane.c2; c++) {
      const fill = style(r, c)?.fill;
      if (!fill || !cols.size(c)) continue;
      const b = cellBox(r, c);
      ctx.fillStyle = fill;
      ctx.fillRect(b.x - 1, b.y - 1, b.w + 1, b.h + 1);
    }
  }
  for (const m of merges) {
    const b = bounds(m);
    ctx.fillStyle = style(m.r1, m.c1)?.fill ?? '#fff';
    ctx.fillRect(b.x, b.y, b.w - 1, b.h - 1);
  }

  // Text
  let font = '';
  const measure = (t: string) => ctx.measureText(t).width;
  const empty = (row: number, col: number) => !cells.get(row, col)?.t && !merged(row, col);
  const write = (row: number, col: number, area: Area) => {
    const cell = cells.get(row, col);
    if (!cell?.t) return;
    const s = cells.styles[cell.s] as CellStyle | undefined;
    if (!s) return;
    const b = bounds(area);
    if (!b.w || !b.h) return;
    // The filter button covers the end of a heading, so the text ends before it.
    if (
      sheet.filter &&
      row === sheet.filter.area.r1 &&
      col >= sheet.filter.area.c1 &&
      col <= sheet.filter.area.c2
    ) {
      if (filterButton(b)) b.w -= 18;
    }
    const nextFont = fontOf(s, zoom);
    if (nextFont !== font) ctx.font = font = nextFont;
    const size = (s.size * 4 * zoom) / 3;
    const pad = PAD * zoom;
    const indent = s.indent * 9 * zoom;
    const align: 'left' | 'center' | 'right' =
      s.align === 'justify' || s.align === 'fill'
        ? 'left'
        : (s.align ?? ({ l: 'left', r: 'right', c: 'center' } as const)[cell.a]);
    const room = b.w - pad * 2 - indent;
    let text = cell.t;
    let list: string[];
    let clip = false;
    if (s.wrap) {
      list = wrap(text, Math.max(4, room), measure);
    } else {
      if (cell.a === 'r') text = fitNumber(text, s.format === 'General', room + 2, measure);
      else text = text.replaceAll('\n', ' ');
      list = [text];
      const wide = measure(text);
      if (wide > room) {
        // Text runs over empty neighbours.
        let [c1, c2] = [area.c1, area.c2];
        let [before, after] = [0, 0];
        const extra = wide - room;
        const needLeft = align === 'right' ? extra : align === 'center' ? extra / 2 : 0;
        const needRight = align === 'left' ? extra : align === 'center' ? extra / 2 : 0;
        const single = area.r1 === area.r2 && area.c1 === area.c2;
        while (single && before < needLeft && c1 > 0 && empty(row, c1 - 1)) before += cols.size(--c1) * zoom;
        while (single && after < needRight && c2 < pane.c2 + 1 && empty(row, c2 + 1))
          after += cols.size(++c2) * zoom;
        clip = before < needLeft || after < needRight;
        if (sheet.gridLines && (before || after)) {
          for (let c = c1; c < c2; c++) {
            const x = cellBox(row, c);
            if (!style(row, c)?.fill && !style(row, c + 1)?.fill) {
              ctx.fillStyle = '#fff';
              ctx.fillRect(x.x + x.w - 1, b.y, 1, b.h - 1);
            }
          }
        }
        if (clip) {
          ctx.save();
          ctx.beginPath();
          ctx.rect(b.x - before, b.y, b.w + before + after, b.h);
          ctx.clip();
        }
      }
    }
    const line = size * 1.3;
    const block = line * list.length;
    if (!clip && block > b.h + 2) {
      clip = true;
      ctx.save();
      ctx.beginPath();
      ctx.rect(b.x, b.y, b.w, b.h);
      ctx.clip();
    }
    let y =
      s.valign === 'top' ? b.y + 1 : s.valign === 'center' ? b.y + (b.h - block) / 2 : b.y + b.h - block - 1;
    // Text that is too tall shows its beginning.
    if (block > b.h) y = b.y;
    ctx.fillStyle = cell.k ?? s.color ?? '#1b1f27';
    ctx.textAlign = align;
    ctx.textBaseline = 'alphabetic';
    const x =
      align === 'left'
        ? b.x + pad + indent
        : align === 'right'
          ? b.x + b.w - pad - indent - 1
          : b.x + b.w / 2;
    for (const part of list) {
      if (y > b.y + b.h) break;
      const base = Math.round((y + line * 0.77) * scene.ratio) / scene.ratio;
      ctx.fillText(part, x, base);
      if (s.underline || s.strike) {
        const w = measure(part);
        const start = align === 'left' ? x : align === 'right' ? x - w : x - w / 2;
        const thick = Math.max(1, size / 15);
        if (s.underline) ctx.fillRect(start, base + size * 0.11, w, thick);
        if (s.strike) ctx.fillRect(start, base - size * 0.27, w, thick);
      }
      y += line;
    }
    if (clip) ctx.restore();
  };
  // Starts further left and ends further right, for text that comes in from outside.
  const reach = 16;
  for (let r = pane.r1; r <= pane.r2; r++) {
    if (!rows.size(r)) continue;
    const from = pane.c1 < sheet.freeze[1] ? pane.c1 : Math.max(sheet.freeze[1], pane.c1 - reach);
    for (let c = from; c <= pane.c2 + 4; c++) {
      if (cols.size(c) && !merged(r, c)) write(r, c, { r1: r, c1: c, r2: r, c2: c });
    }
  }
  for (const m of merges) write(m.r1, m.c1, m);

  // Borders
  for (let r = pane.r1; r <= pane.r2; r++) {
    if (!rows.size(r)) continue;
    for (let c = pane.c1; c <= pane.c2; c++) {
      const borders = style(r, c)?.borders;
      if (!borders || !cols.size(c) || !borders.some(Boolean)) continue;
      const m = merged(r, c);
      const b = cellBox(r, c);
      const [top, right, bottom, left] = borders;
      if (top && !(m && r > m.r1)) edge(ctx, top, b.x - 1, b.y - 1, b.w + 1, true);
      if (bottom && !(m && r < m.r2)) edge(ctx, bottom, b.x - 1, b.y + b.h - 1, b.w + 1, true);
      if (left && !(m && c > m.c1)) edge(ctx, left, b.x - 1, b.y - 1, b.h + 1, false);
      if (right && !(m && c < m.c2)) edge(ctx, right, b.x + b.w - 1, b.y - 1, b.h + 1, false);
    }
  }

  // Selection
  const accent = scene.theme.accent;
  const active = expand(
    { r1: scene.active.row, c1: scene.active.col, r2: scene.active.row, c2: scene.active.col },
    merges,
  );
  const frame = (a: Area, inset = 0) => {
    const b = bounds(a);
    return { x: b.x - 1 + inset, y: b.y - 1 + inset, w: b.w + 1 - inset * 2, h: b.h + 1 - inset * 2 };
  };
  const a = bounds(active);
  for (const area of scene.areas) {
    if (!touches(area, pane)) continue;
    const b = bounds(area);
    if (area.r1 !== area.r2 || area.c1 !== area.c2) {
      ctx.save();
      ctx.beginPath();
      ctx.rect(b.x, b.y, b.w, b.h);
      // The active cell keeps its own colour.
      if (touches(active, area)) ctx.rect(a.x, a.y, a.w - 1, a.h - 1);
      ctx.clip('evenodd');
      ctx.globalAlpha = 0.12;
      ctx.fillStyle = accent;
      ctx.fillRect(b.x, b.y, b.w, b.h);
      ctx.restore();
    }
  }
  const last = scene.areas[scene.areas.length - 1];
  ctx.strokeStyle = accent;
  ctx.lineWidth = 2;
  if (last && touches(last, pane)) {
    const f = frame(last);
    ctx.strokeRect(f.x + 0.5, f.y + 0.5, f.w - 0.5, f.h - 0.5);
    if (scene.areas.length === 1 && !scene.editing) {
      ctx.fillStyle = '#fff';
      ctx.fillRect(f.x + f.w - 5, f.y + f.h - 5, 9, 9);
      ctx.fillStyle = accent;
      ctx.fillRect(f.x + f.w - 4, f.y + f.h - 4, 7, 7);
    }
  } else if (scene.areas.length > 1 && touches(active, pane)) {
    ctx.lineWidth = 1;
    ctx.strokeRect(a.x + 0.5, a.y + 0.5, a.w - 2, a.h - 2);
  }
  const dashed = (area: Area, color: string) => {
    if (!touches(area, pane)) return;
    const f = frame(area);
    ctx.save();
    ctx.strokeStyle = '#fff';
    ctx.lineWidth = 2;
    ctx.strokeRect(f.x + 0.5, f.y + 0.5, f.w, f.h);
    ctx.setLineDash([5, 3]);
    ctx.strokeStyle = color;
    ctx.strokeRect(f.x + 0.5, f.y + 0.5, f.w, f.h);
    ctx.restore();
  };
  if (scene.copied) dashed(scene.copied, accent);
  if (scene.filling) dashed(scene.filling, accent);
  for (const { area, color } of scene.picked) {
    if (!touches(area, pane)) continue;
    const f = frame(area);
    ctx.globalAlpha = 0.1;
    ctx.fillStyle = color;
    ctx.fillRect(f.x, f.y, f.w, f.h);
    ctx.globalAlpha = 1;
    ctx.strokeStyle = color;
    ctx.lineWidth = 2;
    ctx.strokeRect(f.x + 0.5, f.y + 0.5, f.w, f.h);
  }

  // Filter buttons
  const { filter } = sheet;
  if (filter && filter.area.r1 >= pane.r1 && filter.area.r1 <= pane.r2) {
    for (let c = Math.max(pane.c1, filter.area.c1); c <= Math.min(pane.c2, filter.area.c2); c++) {
      const b = cellBox(filter.area.r1, c);
      const button = filterButton(b);
      if (!button) continue;
      const on = filter.active.includes(c);
      ctx.fillStyle = on ? accent : '#fff';
      ctx.strokeStyle = on ? accent : '#9aa3b2';
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.roundRect(button.x + 0.5, button.y + 0.5, button.w - 1, button.h - 1, 3);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = on ? '#fff' : '#4c566a';
      const [mx, my] = [button.x + button.w / 2, button.y + button.h / 2];
      ctx.beginPath();
      ctx.moveTo(mx - 4, my - 2);
      ctx.lineTo(mx + 4, my - 2);
      ctx.lineTo(mx, my + 3);
      ctx.fill();
    }
  }
  ctx.restore();
}

export function filterButton(cell: { x: number; y: number; w: number; h: number }) {
  const size = Math.min(16, cell.h - 3);
  if (size < 8 || cell.w < size + 6) return null;
  return {
    x: Math.round(cell.x + cell.w - size - 2),
    y: Math.round(cell.y + cell.h - size - 2),
    w: size,
    h: size,
  };
}

function edge(
  ctx: CanvasRenderingContext2D,
  border: Border,
  x: number,
  y: number,
  length: number,
  flat: boolean,
) {
  ctx.fillStyle = border.color;
  const thick = { medium: 2, thick: 3 }[border.style as string] ?? 1;
  const shift = thick === 3 ? -1 : 0;
  const rect = (along: number, size: number, across = 0) =>
    flat
      ? ctx.fillRect(x + along, y + shift + across, size, thick)
      : ctx.fillRect(x + shift + across, y + along, thick, size);
  if (border.style === 'dashed' || border.style === 'dotted' || border.style === 'hair') {
    const [on, off] = border.style === 'dashed' ? [4, 3] : [1, 2];
    for (let i = 0; i < length; i += on + off) rect(i, Math.min(on, length - i));
  } else if (border.style === 'double') {
    rect(0, length, -1);
    rect(0, length, 1);
  } else {
    rect(0, length);
  }
}

function drawHeaders(ctx: CanvasRenderingContext2D, scene: Scene, at: Layout) {
  const { theme, sheet, cols, rows, width, height, areas } = scene;
  ctx.textBaseline = 'middle';
  ctx.textAlign = 'center';
  const wholeRows = areas.some((a) => a.c2 - a.c1 === MAX_COLS - 1);
  const wholeCols = areas.some((a) => a.r2 - a.r1 === MAX_ROWS - 1);
  const header = (rowsSide: boolean) => {
    const axis = rowsSide ? rows : cols;
    const runs = rowsSide ? at.rowRuns : at.colRuns;
    const frozen = sheet.freeze[rowsSide ? 0 : 1];
    const place = rowsSide ? at.y : at.x;
    const split = rowsSide ? at.splitY : at.splitX;
    const whole = rowsSide ? wholeRows : wholeCols;
    ctx.fillStyle = theme.header;
    if (rowsSide) ctx.fillRect(0, at.top, at.left, height);
    else ctx.fillRect(at.left, 0, width, at.top);
    for (const [first, last] of runs) {
      const isFrozen = first < frozen;
      const [start, end] = isFrozen
        ? [rowsSide ? at.top : at.left, split]
        : [split, rowsSide ? height : width];
      ctx.save();
      ctx.beginPath();
      if (rowsSide) ctx.rect(0, start, at.left, end - start);
      else ctx.rect(start, 0, end - start, at.top);
      ctx.clip();
      for (let i = first; i <= last; i++) {
        const size = axis.size(i) * scene.zoom;
        if (!size) continue;
        const from = place(i);
        const on = areas.some((a) => (rowsSide ? i >= a.r1 && i <= a.r2 : i >= a.c1 && i <= a.c2));
        if (on) {
          ctx.fillStyle = whole ? theme.accent : theme.headerOn;
          if (rowsSide) ctx.fillRect(0, from, at.left, size);
          else ctx.fillRect(from, 0, size, at.top);
        }
        ctx.fillStyle = theme.line;
        if (rowsSide) ctx.fillRect(0, Math.round(from + size) - 1, at.left, 1);
        else ctx.fillRect(Math.round(from + size) - 1, 0, 1, at.top);
        if (rowsSide ? size < 9 : size < 10) continue;
        ctx.fillStyle = on ? (whole ? theme.background : theme.headerTextOn) : theme.headerText;
        ctx.font = `${on ? 600 : 400} 11.5px "Segoe UI", sans-serif`;
        if (rowsSide) ctx.fillText(String(i + 1), at.left / 2, from + size / 2 + 0.5);
        else ctx.fillText(columnName(i), from + size / 2, at.top / 2 + 0.5);
      }
      ctx.restore();
    }
  };
  header(false);
  header(true);
  ctx.fillStyle = theme.header;
  ctx.fillRect(0, 0, at.left, at.top);
  ctx.fillStyle = theme.line;
  ctx.fillRect(0, at.top - 1, width, 1);
  ctx.fillRect(at.left - 1, 0, 1, height);
  ctx.fillStyle = theme.headerText;
  ctx.beginPath();
  ctx.moveTo(at.left - 5, at.top - 15);
  ctx.lineTo(at.left - 5, at.top - 5);
  ctx.lineTo(at.left - 15, at.top - 5);
  ctx.fill();
}
