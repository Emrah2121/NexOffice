import type { Node as PMNode } from 'prosemirror-model';
import type { EditorState, Transaction } from 'prosemirror-state';
import { schema } from './schema';
import type { StyleInfo } from './types';

/*
 * The contents list is a real Word TOC field, so Word can update it too. The "\n" switch
 * leaves out page numbers, because the editor does not paginate.
 */
const BEGIN =
  '<w:r><w:fldChar w:fldCharType="begin"/></w:r>' +
  '<w:r><w:instrText xml:space="preserve"> TOC \\o "1-3" \\h \\n </w:instrText></w:r>' +
  '<w:r><w:fldChar w:fldCharType="separate"/></w:r>';
const END = '<w:r><w:fldChar w:fldCharType="end"/></w:r>';
const isBegin = (n: PMNode) => n.type.name === 'opaque' && / TOC .*\\o/.test(n.attrs.xml);
const isEnd = (n: PMNode) => n.type.name === 'opaque' && n.attrs.xml.includes('fldCharType="end"');

interface Heading {
  pos: number;
  level: number;
  text: string;
  bookmark: string | null;
}

const bookmarkOf = (node: PMNode) => {
  let name: string | null = null;
  node.forEach((child) => {
    if (child.type.name === 'opaque')
      name ??= /<w:bookmarkStart[^>]*w:name="(_Toc[^"]*)"/.exec(child.attrs.xml)?.[1] ?? null;
  });
  return name;
};

export function headings(doc: PMNode, styles: StyleInfo[]): Heading[] {
  const outline = new Map(styles.filter((s) => s.outline !== null).map((s) => [s.id, s.outline as number]));
  const out: Heading[] = [];
  doc.descendants((node, pos) => {
    if (node.type.name !== 'paragraph') return !node.isAtom;
    const level = outline.get(node.attrs.style);
    const text = node.textContent.trim();
    if (level !== undefined && level < 3 && text) out.push({ pos, level, text, bookmark: bookmarkOf(node) });
    return false;
  });
  return out;
}

/** The top-level blocks an existing contents list covers. */
function existing(doc: PMNode): { from: number; to: number } | null {
  let from = -1;
  let to = -1;
  doc.forEach((block, offset) => {
    if (to >= 0) return;
    block.forEach((child) => {
      if (from < 0 && isBegin(child)) from = offset;
      else if (from >= 0 && to < 0 && isEnd(child)) to = offset + block.nodeSize;
    });
  });
  return from >= 0 && to >= 0 ? { from, to } : null;
}

export const hasContents = (doc: PMNode) => existing(doc) !== null;

/** Inserts the contents list at the cursor, or rebuilds the one that is there. */
export function buildContents(state: EditorState, styles: StyleInfo[]): Transaction | null {
  const found = headings(state.doc, styles);
  if (!found.length) return null;
  const tr = state.tr;
  let next = 1;
  state.doc.descendants((node) => {
    if (node.type.name === 'opaque') {
      const id = /<w:bookmarkStart[^>]*w:id="(\d+)"/.exec(node.attrs.xml)?.[1];
      if (id) next = Math.max(next, Number(id) + 1);
    }
  });
  for (const heading of found) {
    if (heading.bookmark) continue;
    const id = next++;
    heading.bookmark = `_Toc${Date.now() % 1e8}${id}`;
    const mark = `<w:bookmarkStart w:id="${id}" w:name="${heading.bookmark}"/><w:bookmarkEnd w:id="${id}"/>`;
    tr.insert(tr.mapping.map(heading.pos) + 1, schema.nodes.opaque.create({ xml: mark }));
  }
  const entries = found.map((heading, index) => {
    const content: PMNode[] = [];
    if (index === 0) content.push(schema.nodes.opaque.create({ xml: BEGIN }));
    content.push(schema.text(heading.text, [schema.marks.link.create({ href: `#${heading.bookmark}` })]));
    if (index === found.length - 1) content.push(schema.nodes.opaque.create({ xml: END }));
    return schema.nodes.paragraph.create({ style: `TOC${heading.level + 1}` }, content);
  });
  const range = existing(tr.doc);
  if (range) {
    tr.replaceWith(range.from, range.to, entries);
  } else {
    const $at = tr.doc.resolve(tr.mapping.map(state.selection.from));
    const at = $at.depth ? $at.before(1) : $at.pos;
    tr.insert(at, entries);
  }
  return tr;
}
