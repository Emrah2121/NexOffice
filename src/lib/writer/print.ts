import { DOMSerializer, type Node as PMNode } from 'prosemirror-model';
import type { PageSize } from '$lib/types';
import { markers, markerStyle } from './numbering';
import { schema } from './schema';
import { styleSheet } from './styles';
import type { HeaderFooter, Lists, PageSetup, StyleInfo } from './types';

/** A CSS `content` value for header text, with page counters for the tokens. */
export function marginContent(text: string): string {
  const parts = text.split(/(\{pages?\})/).filter(Boolean);
  return parts
    .map((part) => {
      if (part === '{page}') return 'counter(page)';
      if (part === '{pages}') return 'counter(pages)';
      const escaped = [...part].map((c) =>
        /[\p{L}\p{N} .,:;()-]/u.test(c) ? c : `\\${c.codePointAt(0)?.toString(16)} `,
      );
      return `"${escaped.join('')}"`;
    })
    .join(' ');
}

function marginBoxes(content: HeaderFooter, edge: 'top' | 'bottom', font: string): string {
  const boxes = { left: [] as string[], center: [] as string[], right: [] as string[] };
  for (const p of content.paragraphs) {
    const side = p.align === 'center' || p.align === 'right' ? p.align : 'left';
    boxes[side].push(p.text);
  }
  return Object.entries(boxes)
    .filter(([, lines]) => lines.some((l) => l.trim()))
    .map(
      ([side, lines]) =>
        `@${edge}-${side}{content:${marginContent(lines.join('\n'))};white-space:pre;font:9pt ${font};color:#444}`,
    )
    .join('');
}

export interface PrintSource {
  doc: PMNode;
  page: PageSetup;
  header: HeaderFooter;
  footer: HeaderFooter;
  styles: StyleInfo[];
  defaultStyle: string;
  lists: Lists;
}

export function renderPrint(root: HTMLElement, source: PrintSource): PageSize {
  const { doc, page, lists } = source;
  const body = document.createElement('div');
  body.className = 'nex-doc';
  body.append(DOMSerializer.fromSchema(schema).serializeFragment(doc.content, { document }));

  // The editor adds list markers as decorations; here they go on the elements directly.
  const paragraphs = body.querySelectorAll<HTMLElement>('p, h1, h2, h3, h4, h5, h6');
  const byPosition = new Map(markers(doc, lists).map((m) => [m.pos, m]));
  let index = 0;
  doc.descendants((node, pos) => {
    if (node.type.name === 'paragraph') {
      const element = paragraphs[index++];
      const marker = byPosition.get(pos);
      if (marker && element) {
        element.dataset.marker = marker.text;
        element.style.cssText += `;${markerStyle(marker)}`;
      }
      // An empty paragraph still takes up a line.
      if (element && !node.childCount) element.append(document.createElement('br'));
      return false;
    }
    return !node.isAtom;
  });
  for (const table of body.querySelectorAll('table')) sizeColumns(table);
  // Preserved content that cannot be drawn is marked in the output instead of vanishing.
  for (const block of body.querySelectorAll<HTMLElement>('.opaque-block')) {
    if (!block.textContent) block.textContent = `[${block.dataset.label}]`;
  }

  const base = source.styles.find((s) => s.id === source.defaultStyle);
  const font = `"${(base?.font ?? 'Calibri').replace(/["\\]/g, '')}",sans-serif`;
  const style = document.createElement('style');
  style.textContent = `${styleSheet(source.styles, source.defaultStyle, '#print-root .nex-doc')}
@page{size:${page.width}mm ${page.height}mm;margin:${page.top}mm ${page.right}mm ${page.bottom}mm ${page.left}mm;
${marginBoxes(source.header, 'top', font)}${marginBoxes(source.footer, 'bottom', font)}}`;
  root.replaceChildren(style, body);
  return { width: page.width, height: page.height };
}

function sizeColumns(table: HTMLTableElement) {
  const widths: number[] = [];
  for (const cell of table.rows[0]?.cells ?? []) {
    const given = cell.dataset.colwidth?.split(',').map(Number);
    for (let i = 0; i < cell.colSpan; i++) widths.push(given?.[i] ?? 0);
  }
  if (!widths.length || widths.some((w) => !w)) {
    table.style.width = '100%';
    return;
  }
  const group = document.createElement('colgroup');
  for (const width of widths) {
    const col = document.createElement('col');
    col.style.width = `${width}px`;
    group.append(col);
  }
  table.prepend(group);
  table.style.width = `${widths.reduce((a, b) => a + b, 0)}px`;
}
