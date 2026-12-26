import { flushSync, mount, unmount } from 'svelte';
import { ipc, mediaUrl } from '$lib/ipc';
import type { PageSize } from '$lib/types';
import { columnName, contains, touches } from './address';
import ChartView from './ChartView.svelte';
import { EMU, PLAIN, type SheetEditor } from './editor.svelte';
import type { Area, CellStyle, CellView, Corner } from './types';

/** Paper numbers as files store them, in millimetres. */
export const PAPERS = [
  { id: 9, name: 'A4', width: 210, height: 297 },
  { id: 8, name: 'A3', width: 297, height: 420 },
  { id: 11, name: 'A5', width: 148, height: 210 },
  { id: 1, name: 'Letter', width: 216, height: 279 },
  { id: 5, name: 'Legal', width: 216, height: 356 },
];
const MARGIN = 12;
const PX = 96 / 25.4;
const MAX_CELLS = 200_000;
const HEAD = { width: 40, height: 20 };

const css = (style: CellStyle, side: string, align: string, scale: number) => {
  const size = (style.size * 4 * scale) / 3;
  const justify = { left: 'flex-start', center: 'center', right: 'flex-end' }[align];
  const vertical = { top: 'flex-start', center: 'center', bottom: 'flex-end' }[style.valign];
  const line = `${style.underline ? 'underline ' : ''}${style.strike ? 'line-through' : ''}`;
  return [
    side,
    `font:${style.italic ? 'italic ' : ''}${style.bold ? 700 : 400} ${size}px/1.3 "${style.font.replace(/["\\;]/g, '')}",Calibri,sans-serif`,
    `justify-content:${justify};align-items:${vertical};text-align:${align}`,
    `padding:0 ${3 * scale}px;color:${style.color ?? '#000'}`,
    style.indent ? `padding-${align === 'right' ? 'right' : 'left'}:${(3 + style.indent * 9) * scale}px` : '',
    line ? `text-decoration:${line}` : '',
    `white-space:${style.wrap ? 'pre-wrap' : 'pre'}`,
  ].join(';');
};

/** Splits lines into pages that hold at most `room` pixels. */
export function split(sizes: number[], room: number): [first: number, last: number][] {
  const pages: [number, number][] = [];
  let first = 0;
  let used = 0;
  sizes.forEach((size, i) => {
    if (used + size > room && i > first) {
      pages.push([first, i - 1]);
      first = i;
      used = 0;
    }
    used += size;
  });
  if (sizes.length) pages.push([first, sizes.length - 1]);
  return pages;
}

/** Lays the sheet out on pages. Positions match the grid, so nothing moves in print. */
export async function renderPrint(root: HTMLElement, editor: SheetEditor): Promise<PageSize> {
  const { sheet, rows, cols, tab, index, cells } = editor;
  const setup = sheet.page;
  const paper = PAPERS.find((p) => p.id === setup.paper) ?? PAPERS[0];
  const [width, height] = setup.landscape ? [paper.height, paper.width] : [paper.width, paper.height];
  let [lastRow, lastCol] = [sheet.used[0] - 1, sheet.used[1] - 1];
  for (const o of sheet.objects) {
    lastRow = Math.max(lastRow, o.to.row);
    lastCol = Math.max(lastCol, o.to.col);
  }
  lastRow = Math.max(0, lastRow);
  lastCol = Math.max(0, lastCol);
  if ((lastRow + 1) * (lastCol + 1) > MAX_CELLS) {
    throw {
      code: 'too_large',
      message: 'This sheet is too large to print. Hide or delete rows and columns that are not needed.',
    };
  }

  const found = new Map<string, CellView>();
  const whole: Area = { r1: 0, c1: 0, r2: lastRow, c2: lastCol };
  const step = Math.max(1, Math.floor(80_000 / (lastCol + 1)));
  const styles: { rows: [number, number][]; cols: [number, number, number][] } = { rows: [], cols: [] };
  for (let r = 0; r <= lastRow; r += step) {
    const area = { ...whole, r1: r, r2: Math.min(lastRow, r + step - 1) };
    // The styles come first through the cache, which numbers them.
    await cells.read({ ...area, r2: area.r1, c2: 0 });
    const [part] = await ipc.sheetWindow(tab.id, index, [area], cells.styles.length);
    for (const c of part.cells) found.set(`${c.r},${c.c}`, c);
    styles.rows.push(...part.rowStyles);
    styles.cols = part.colStyles;
  }
  const rowStyles = new Map(styles.rows);
  const styleOf = (r: number, c: number): CellStyle =>
    cells.styles[
      found.get(`${r},${c}`)?.s ??
        rowStyles.get(r) ??
        styles.cols.find(([a, b]) => c >= a && c <= b)?.[2] ??
        0
    ] ?? PLAIN;

  const head = setup.headings ? HEAD : { width: 0, height: 0 };
  const room = { x: (width - MARGIN * 2) * PX - 1, y: (height - MARGIN * 2) * PX - 1 };
  const total = cols.offset(lastCol + 1) + head.width;
  const scale = setup.fitWidth ? Math.min(1, room.x / total) : 1;
  const sizes = (axis: typeof rows, last: number) =>
    Array.from({ length: last + 1 }, (_, i) => axis.size(i) * scale);
  const across = split(sizes(cols, lastCol), room.x - head.width * scale);
  const down = split(sizes(rows, lastRow), room.y - head.height * scale);

  const style = document.createElement('style');
  style.textContent = `@page{size:${width}mm ${height}mm;margin:${MARGIN}mm}
#print-root .page{position:relative;overflow:hidden;width:${room.x}px;height:${room.y}px;break-after:page}
#print-root .page:last-child{break-after:auto}
#print-root .page>div{position:absolute;display:flex;box-sizing:border-box}
#print-root .page>div>span{flex:none;max-width:none}
#print-root .page>.wrap>span{flex:0 1 auto;max-width:100%;overflow-wrap:anywhere}
#print-root .page>.cut{overflow:hidden}`;
  const pages: HTMLElement[] = [];
  const point = (c: Corner) => ({
    x: cols.offset(c.col) + Math.min(c.dx / EMU, cols.size(c.col)),
    y: rows.offset(c.row) + Math.min(c.dy / EMU, rows.size(c.row)),
  });

  for (const [r1, r2] of down) {
    for (const [c1, c2] of across) {
      const area = { r1, c1, r2, c2 };
      const page = document.createElement('div');
      page.className = 'page';
      const left = head.width * scale - cols.offset(c1) * scale;
      const top = head.height * scale - rows.offset(r1) * scale;
      const x = (c: number) => left + cols.offset(c) * scale;
      const y = (r: number) => top + rows.offset(r) * scale;
      const put = (cssText: string, text = '', className = '') => {
        const element = document.createElement('div');
        element.style.cssText = cssText;
        element.className = className;
        if (text) {
          const span = document.createElement('span');
          span.textContent = text;
          element.append(span);
        }
        page.append(element);
      };
      // One more pixel lets neighbours share their line instead of drawing two.
      const box = (a: Area, more = 0) =>
        `left:${x(a.c1)}px;top:${y(a.r1)}px;width:${x(a.c2 + 1) - x(a.c1) + more}px;height:${y(a.r2 + 1) - y(a.r1) + more}px`;
      const merges = sheet.merges.filter((m) => touches(m, area));
      let used = false;
      const texts: (() => void)[] = [];
      for (let r = r1; r <= r2; r++) {
        if (!rows.size(r)) continue;
        for (let c = c1; c <= c2; c++) {
          if (!cols.size(c)) continue;
          const merge = merges.find((m) => contains(m, r, c));
          // A merged range is drawn by its first cell on this page.
          if (merge && (r !== Math.max(r1, merge.r1) || c !== Math.max(c1, merge.c1))) continue;
          const [sr, sc] = merge ? [merge.r1, merge.c1] : [r, c];
          const s = styleOf(sr, sc);
          const cell = found.get(`${sr},${sc}`);
          const spot = merge ?? { r1: r, c1: c, r2: r, c2: c };
          const last = merge ? styleOf(merge.r2, merge.c2) : s;
          const lines = [s.borders[0], last.borders[1], last.borders[2], s.borders[3]].map((b, i) => {
            if (!b) return setup.gridLines && (i === 1 || i === 2) ? '1px solid #c8ccd2' : '';
            const px = { medium: 2, thick: 3, double: 3 }[b.style as string] ?? 1;
            const kind =
              b.style === 'hair'
                ? 'dotted'
                : ['dashed', 'dotted', 'double'].includes(b.style)
                  ? b.style
                  : 'solid';
            return `${px}px ${kind} ${b.color}`;
          });
          if (s.fill || lines.some(Boolean)) {
            used ||= Boolean(s.fill) || s.borders.some(Boolean);
            const edges = ['top', 'right', 'bottom', 'left'].map((n, i) =>
              lines[i] ? `border-${n}:${lines[i]}` : '',
            );
            put(`${box(spot, 1)};${s.fill ? `background:${s.fill};` : ''}${edges.filter(Boolean).join(';')}`);
          }
          if (cell?.t) {
            used = true;
            const align =
              s.align === 'justify' || s.align === 'fill'
                ? 'left'
                : (s.align ?? { l: 'left', r: 'right', c: 'center' }[cell.a]);
            const beside = align === 'right' ? c - 1 : spot.c2 + 1;
            const cut = !s.wrap && Boolean(found.get(`${r},${beside}`)?.t);
            // Text goes above all fills and lines.
            texts.push(() =>
              put(
                css(s, box(spot), align, scale) + (cell.k ? `;color:${cell.k}` : ''),
                cell.t,
                `${s.wrap ? 'wrap ' : ''}${cut ? 'cut' : ''}`,
              ),
            );
          }
        }
      }
      texts.forEach((write) => write());
      if (setup.headings) {
        const base = `font:11px/1 "Segoe UI",sans-serif;align-items:center;justify-content:center;background:#eee;outline:1px solid #c8ccd2`;
        const [w, h] = [head.width * scale, head.height * scale];
        for (let c = c1; c <= c2; c++)
          if (cols.size(c))
            put(`left:${x(c)}px;top:0;width:${cols.size(c) * scale}px;height:${h}px;${base}`, columnName(c));
        for (let r = r1; r <= r2; r++)
          if (rows.size(r))
            put(`left:0;top:${y(r)}px;width:${w}px;height:${rows.size(r) * scale}px;${base}`, String(r + 1));
      }
      for (const o of sheet.objects) {
        if (!touches({ r1: o.from.row, c1: o.from.col, r2: o.to.row, c2: o.to.col }, area)) continue;
        const [a, b] = [point(o.from), point(o.to)];
        const [w, h] = [b.x - a.x, b.y - a.y];
        const holder = document.createElement('div');
        holder.style.cssText = `left:${left + a.x * scale}px;top:${top + a.y * scale}px;width:${w * scale}px;height:${h * scale}px`;
        if (o.image) {
          const image = document.createElement('img');
          image.src = mediaUrl(tab.id, o.image);
          image.style.cssText = 'width:100%;height:100%';
          holder.append(image);
        } else if (o.chart) {
          const inner = document.createElement('div');
          inner.style.cssText = `transform:scale(${scale});transform-origin:0 0`;
          holder.append(inner);
          const data = editor.charts[o.id] ?? [];
          // Only the drawing is needed, not a live component.
          const target = document.createElement('div');
          const chart = mount(ChartView, { target, props: { chart: o.chart, data, width: w, height: h } });
          flushSync();
          inner.append(...[...target.children].map((c) => c.cloneNode(true)));
          void unmount(chart);
        } else {
          continue;
        }
        used = true;
        page.append(holder);
      }
      // Pages without anything on them are left out.
      if (used || setup.gridLines) pages.push(page);
    }
  }
  if (!pages.length) {
    const page = document.createElement('div');
    page.className = 'page';
    pages.push(page);
  }
  root.replaceChildren(style, ...pages);
  return { width, height };
}
