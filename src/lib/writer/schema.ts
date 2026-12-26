import {
  Schema,
  type Attrs,
  type DOMOutputSpec,
  type MarkSpec,
  type Node as PMNode,
  type NodeSpec,
} from 'prosemirror-model';
import { mediaUrl } from '$lib/ipc';

/** CSS class for a paragraph style id, which may contain any character. */
export const styleClass = (id: string) =>
  'ps-' + id.replace(/[^\w-]/g, (c) => `_${c.codePointAt(0)?.toString(16)}`);

export const cssFont = (family: string) => `"${family.replace(/["\\]/g, '')}"`;

const num = (v: string) => {
  const n = parseFloat(v);
  return Number.isFinite(n) ? n : null;
};
/** A CSS length in points. */
function points(value: string): number | null {
  const n = num(value);
  if (n === null) return null;
  if (value.endsWith('px')) return Math.round(n * 0.75 * 100) / 100;
  if (value.endsWith('pt')) return n;
  return null;
}

/** `rgb()` or hex to `#rrggbb`; transparent and unknown are null. */
export function toHex(value: string): string | null {
  const v = value.trim().toLowerCase();
  if (/^#[0-9a-f]{6}$/.test(v)) return v;
  if (/^#[0-9a-f]{3}$/.test(v)) return '#' + [...v.slice(1)].map((c) => c + c).join('');
  const m = /^rgba?\((\d+)[, ]+(\d+)[, ]+(\d+)(?:[,/ ]+([\d.]+))?\)$/.exec(v);
  if (!m || m[4] === '0') return null;
  return '#' + [m[1], m[2], m[3]].map((n) => Math.min(255, Number(n)).toString(16).padStart(2, '0')).join('');
}

export function paragraphStyle(a: Attrs): string {
  const css: string[] = [];
  if (a.align) css.push(`text-align:${a.align}`);
  if (a.indent != null) css.push(`margin-left:${a.indent}pt`);
  if (a.indentRight != null) css.push(`margin-right:${a.indentRight}pt`);
  if (a.firstLine != null) css.push(`text-indent:${a.firstLine}pt`);
  if (a.before != null) css.push(`margin-top:${a.before}pt`);
  if (a.after != null) css.push(`margin-bottom:${a.after}pt`);
  if (a.line != null) css.push(`line-height:${lineHeight(a.line)}`);
  return css.join(';');
}

/** Office's "single" spacing is the font's natural height, about 1.2 times its size. */
export const lineHeight = (multiple: number) => Math.round(multiple * 1.2 * 1000) / 1000;

const PARAGRAPH_ATTRS = {
  style: { default: null },
  align: { default: null },
  indent: { default: null },
  indentRight: { default: null },
  firstLine: { default: null },
  before: { default: null },
  after: { default: null },
  line: { default: null },
  breakBefore: { default: false },
  list: { default: null },
  level: { default: 0 },
  listFromStyle: { default: false },
  ppr: { default: null },
  sect: { default: null },
};

const HEADINGS = [1, 2, 3, 4, 5, 6];

function pasteAlign(el: HTMLElement) {
  const a = el.style.textAlign;
  return ['left', 'center', 'right', 'justify'].includes(a) ? a : null;
}

const nodes: Record<string, NodeSpec> = {
  doc: { content: 'block+' },
  paragraph: {
    group: 'block',
    content: 'inline*',
    attrs: PARAGRAPH_ATTRS,
    parseDOM: [
      {
        tag: 'p',
        getAttrs: (el) => ({
          align: pasteAlign(el),
          list: el.dataset.list ?? null,
          level: Number(el.dataset.level ?? 0),
        }),
      },
      ...HEADINGS.map((n) => ({
        tag: `h${n}`,
        getAttrs: (el: HTMLElement) => ({ style: `Heading${n}`, align: pasteAlign(el) }),
      })),
      { tag: 'blockquote', getAttrs: () => ({ style: 'Quote' }), contentElement: (el) => el as HTMLElement },
      { tag: 'div', priority: 10 },
      { tag: 'pre', preserveWhitespace: 'full' as const },
    ],
    toDOM(node): DOMOutputSpec {
      const a = node.attrs;
      const heading = /^Heading([1-6])$/.exec(a.style ?? '');
      const attrs: Record<string, string> = {};
      if (a.style) attrs.class = styleClass(a.style);
      const css = paragraphStyle(a);
      if (css) attrs.style = css;
      if (a.breakBefore) attrs['data-break'] = '';
      if (a.sect) attrs['data-section'] = '';
      return [heading ? `h${heading[1]}` : 'p', attrs, 0];
    },
  },
  table: {
    group: 'block',
    content: 'table_row+',
    tableRole: 'table',
    isolating: true,
    attrs: {
      borders: { default: true },
      tblpr: { default: null },
      width: { default: null },
      grid: { default: null },
    },
    parseDOM: [{ tag: 'table' }],
    toDOM: (node) => ['table', node.attrs.borders ? {} : { class: 'plain' }, ['tbody', 0]],
  },
  table_row: {
    content: 'table_cell*',
    tableRole: 'row',
    attrs: { trpr: { default: null } },
    parseDOM: [{ tag: 'tr' }],
    toDOM: () => ['tr', 0],
  },
  table_cell: {
    content: 'block+',
    tableRole: 'cell',
    isolating: true,
    attrs: {
      colspan: { default: 1 },
      rowspan: { default: 1 },
      colwidth: { default: null },
      background: { default: null },
      valign: { default: null },
      tcpr: { default: null },
    },
    parseDOM: ['td', 'th'].map((tag) => ({
      tag,
      getAttrs: (el: HTMLElement) => {
        const cell = el as HTMLTableCellElement;
        const span = (n: number) => Math.max(1, Math.min(63, n || 1));
        return {
          colspan: span(cell.colSpan),
          rowspan: Math.max(1, Math.min(500, cell.rowSpan || 1)),
          background: toHex(el.style.backgroundColor),
        };
      },
    })),
    toDOM(node) {
      const a = node.attrs;
      const attrs: Record<string, string> = {};
      if (a.colspan > 1) attrs.colspan = String(a.colspan);
      if (a.rowspan > 1) attrs.rowspan = String(a.rowspan);
      if (a.colwidth) attrs['data-colwidth'] = a.colwidth.join(',');
      const css = [
        a.background && `background-color:${a.background}`,
        a.valign && `vertical-align:${a.valign}`,
      ].filter(Boolean);
      if (css.length) attrs.style = css.join(';');
      return ['td', attrs, 0];
    },
  },
  opaque_block: {
    group: 'block',
    atom: true,
    attrs: { xml: { default: '' }, label: { default: '' }, text: { default: '' } },
    toDOM: (node) => [
      'div',
      { class: node.attrs.label ? 'opaque-block' : 'opaque-hidden', 'data-label': node.attrs.label },
      node.attrs.text ?? '',
    ],
  },
  text: { group: 'inline' },
  hard_break: {
    group: 'inline',
    inline: true,
    selectable: false,
    parseDOM: [{ tag: 'br' }],
    toDOM: () => ['br'],
  },
  page_break: { group: 'inline', inline: true, atom: true, toDOM: () => ['span', { class: 'page-break' }] },
  image: {
    group: 'inline',
    inline: true,
    draggable: true,
    attrs: {
      media: {},
      doc: { default: '' },
      width: { default: 100 },
      height: { default: 100 },
      alt: { default: '' },
      floating: { default: false },
      xml: { default: null },
    },
    toDOM: (node) => [
      'img',
      {
        src: mediaUrl(node.attrs.doc, node.attrs.media),
        alt: node.attrs.alt,
        style: `width:${node.attrs.width}pt;height:${node.attrs.height}pt`,
      },
    ],
  },
  opaque: {
    group: 'inline',
    inline: true,
    atom: true,
    attrs: { xml: { default: '' }, label: { default: '' }, text: { default: '' } },
    toDOM(node) {
      const { label, text } = node.attrs;
      if (!label) return ['span', { class: 'opaque-hidden' }];
      // The number is counted by the style sheet, in document order.
      if (label === 'Footnote' || label === 'Endnote') {
        return [
          'sup',
          { class: `opaque-note ${label.toLowerCase()}`, 'data-tip': `${label}. Kept when you save.` },
        ];
      }
      return ['span', { class: 'opaque', 'data-tip': `${label}. Kept when you save.` }, text || label];
    },
  },
};

const span = (style: string): DOMOutputSpec => ['span', { style }, 0];

const marks: Record<string, MarkSpec> = {
  link: {
    attrs: { href: {}, title: { default: null } },
    inclusive: false,
    parseDOM: [
      {
        tag: 'a[href]',
        getAttrs: (el) => {
          const href = el.getAttribute('href') ?? '';
          return /^(https?:|mailto:|#)/i.test(href) ? { href, title: el.getAttribute('title') } : false;
        },
      },
    ],
    toDOM: (m) => ['a', { href: m.attrs.href, ...(m.attrs.title ? { title: m.attrs.title } : {}) }, 0],
  },
  inserted: { attrs: { xml: {} }, inclusive: false, toDOM: () => ['ins', 0] },
  bold: {
    attrs: { on: { default: true } },
    parseDOM: [
      { tag: 'strong' },
      { tag: 'b', getAttrs: (el) => (el.style.fontWeight === 'normal' ? false : null) },
      { style: 'font-weight', getAttrs: (v) => (/^(bold|bolder|[6-9]\d\d)$/.test(v) ? null : false) },
    ],
    toDOM: (m) => (m.attrs.on ? ['strong', 0] : span('font-weight:normal')),
  },
  italic: {
    attrs: { on: { default: true } },
    parseDOM: [{ tag: 'em' }, { tag: 'i' }, { style: 'font-style=italic' }],
    toDOM: (m) => (m.attrs.on ? ['em', 0] : span('font-style:normal')),
  },
  underline: {
    attrs: { style: { default: 'single' } },
    parseDOM: [{ tag: 'u' }, { style: 'text-decoration=underline' }],
    toDOM: (m) =>
      m.attrs.style === 'none'
        ? span('text-decoration:none')
        : ['u', m.attrs.style === 'double' ? { style: 'text-decoration-style:double' } : {}, 0],
  },
  strike: {
    parseDOM: [{ tag: 's' }, { tag: 'del' }, { tag: 'strike' }, { style: 'text-decoration=line-through' }],
    toDOM: () => ['s', 0],
  },
  color: {
    attrs: { color: {} },
    parseDOM: [{ style: 'color', getAttrs: (v) => pick(toHex(v), 'color', '#000000') }],
    toDOM: (m) => span(`color:${m.attrs.color}`),
  },
  highlight: {
    attrs: { color: {} },
    parseDOM: [{ style: 'background-color', getAttrs: (v) => pick(toHex(v), 'color', '#ffffff') }],
    toDOM: (m) => span(`background-color:${m.attrs.color}`),
  },
  font: {
    attrs: { family: {} },
    parseDOM: [
      {
        style: 'font-family',
        getAttrs: (v) => {
          const family = v
            .split(',')[0]
            .trim()
            .replace(/^["']|["']$/g, '');
          return family && !/^(inherit|initial|serif|sans-serif|monospace|system-ui)$/.test(family)
            ? { family }
            : false;
        },
      },
    ],
    toDOM: (m) => span(`font-family:${cssFont(m.attrs.family)}`),
  },
  size: {
    attrs: { size: {} },
    parseDOM: [
      {
        style: 'font-size',
        getAttrs: (v) => {
          const size = points(v);
          return size ? { size: Math.round(size * 2) / 2 } : false;
        },
      },
    ],
    toDOM: (m) => span(`font-size:${m.attrs.size}pt`),
  },
  vert: {
    attrs: { align: {} },
    parseDOM: [
      { tag: 'sup', attrs: { align: 'superscript' } },
      { tag: 'sub', attrs: { align: 'subscript' } },
    ],
    toDOM: (m) => [m.attrs.align === 'subscript' ? 'sub' : 'sup', 0],
  },
  /** Run properties with no control in NexOffice; carried so that saving keeps them. */
  rpr: {
    attrs: { xml: {} },
    toDOM(m) {
      const on = (tag: string) => new RegExp(`<w:${tag}(/>| w:val="(1|true|on)")`).test(m.attrs.xml);
      if (on('caps')) return span('text-transform:uppercase');
      if (on('smallCaps')) return span('font-variant:small-caps');
      return ['span', 0];
    },
  },
};

function pick(color: string | null, name: string, ignored: string) {
  return color && color !== ignored ? { [name]: color } : false;
}

export const schema = new Schema({ nodes, marks });

/** The model as Rust expects it: attributes at their default value are left out. */
export function toModel(node: PMNode): Record<string, unknown> {
  const clean = (attrs: Attrs, spec: Record<string, { default?: unknown }> | undefined, drop?: string) => {
    const out: Record<string, unknown> = {};
    for (const [key, value] of Object.entries(attrs)) {
      if (value !== null && key !== drop && value !== spec?.[key]?.default) out[key] = value;
    }
    return out;
  };
  const out: Record<string, unknown> = { type: node.type.name };
  if (node.isText) out.text = node.text;
  const attrs = clean(node.attrs, node.type.spec.attrs as never, 'doc');
  if (node.type.name === 'table') attrs.borders = node.attrs.borders;
  if (Object.keys(attrs).length) out.attrs = attrs;
  if (node.marks.length) out.marks = node.marks.map((m) => ({ type: m.type.name, attrs: m.attrs }));
  if (node.childCount) out.content = node.children.map(toModel);
  return out;
}

/** Adds the document id that image addresses need, then parses. */
export function fromModel(model: unknown, doc: string): PMNode {
  const visit = (node: { type: string; attrs?: Record<string, unknown>; content?: unknown[] }): unknown => ({
    ...node,
    ...(node.type === 'image' ? { attrs: { ...node.attrs, doc } } : {}),
    ...(node.content ? { content: node.content.map((c) => visit(c as never)) } : {}),
  });
  const node = schema.nodeFromJSON(visit(model as never));
  node.check();
  return node;
}
