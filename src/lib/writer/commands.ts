import { splitBlockAs } from 'prosemirror-commands';
import type { Attrs, MarkType, Node as PMNode } from 'prosemirror-model';
import { TextSelection, type Command, type EditorState, type Transaction } from 'prosemirror-state';
import { CellSelection } from 'prosemirror-tables';
import { isListed } from './numbering';
import { schema } from './schema';

const paragraph = schema.nodes.paragraph;

/** Calls `visit` for each paragraph the selection touches. */
export function eachParagraph(state: EditorState, visit: (node: PMNode, pos: number) => void) {
  const seen = new Set<number>();
  for (const { $from, $to } of state.selection.ranges) {
    state.doc.nodesBetween($from.pos, $to.pos, (node, pos) => {
      if (node.type === paragraph && !seen.has(pos)) {
        seen.add(pos);
        visit(node, pos);
      }
    });
  }
}

export function setParagraph(change: (attrs: Attrs) => Attrs): Command {
  return (state, dispatch) => {
    const tr = state.tr;
    eachParagraph(state, (node, pos) =>
      tr.setNodeMarkup(pos, undefined, { ...node.attrs, ...change(node.attrs) }),
    );
    if (!tr.docChanged) return false;
    dispatch?.(tr.scrollIntoView());
    return true;
  };
}

/** Sets a mark over the selection, or for the next typed text. Null removes it. */
export function setMark(type: MarkType, attrs: Attrs | null): Command {
  return (state, dispatch) => {
    const tr = state.tr;
    if (state.selection.empty) {
      if (attrs) tr.addStoredMark(type.create(attrs));
      else tr.removeStoredMark(type);
    } else {
      for (const { $from, $to } of state.selection.ranges) {
        if (attrs) tr.addMark($from.pos, $to.pos, type.create(attrs));
        else tr.removeMark($from.pos, $to.pos, type);
      }
    }
    dispatch?.(tr);
    return true;
  };
}

export const clearFormatting: Command = (state, dispatch) => {
  const tr = state.tr;
  const keep = new Set(['link', 'inserted']);
  for (const type of Object.values(schema.marks)) {
    if (keep.has(type.name)) continue;
    if (state.selection.empty) tr.removeStoredMark(type);
    else for (const { $from, $to } of state.selection.ranges) tr.removeMark($from.pos, $to.pos, type);
  }
  dispatch?.(tr);
  return true;
};

export function insertInline(node: PMNode): Command {
  return (state, dispatch) => {
    dispatch?.(state.tr.replaceSelectionWith(node, false).scrollIntoView());
    return true;
  };
}

/** Enter: splits the paragraph, leaves an empty list item, and follows a heading with body text. */
export const enter: Command = (state, dispatch) => {
  const { $from, empty } = state.selection;
  const node = $from.parent;
  if (node.type !== paragraph) return false;
  if (empty && node.childCount === 0 && isListed(node.attrs)) return outdentList(state, dispatch);
  const marks = state.storedMarks ?? ($from.parentOffset ? $from.marks() : null);
  return splitBlockAs((parent, atEnd) => {
    const heading = /^(heading|title|subtitle)/i.test(parent.attrs.style ?? '');
    const attrs = { ...parent.attrs, breakBefore: false };
    return { type: paragraph, attrs: atEnd && heading ? { ...attrs, style: null, ppr: null } : attrs };
  })(
    state,
    dispatch &&
      ((tr: Transaction) => {
        // A section break belongs to the last of the two paragraphs.
        const $new = tr.selection.$from;
        if ($new.parent.attrs.sect) {
          const before = $new.before() - 1;
          const start = tr.doc.resolve(before).before();
          const previous = tr.doc.nodeAt(start);
          if (previous) tr.setNodeMarkup(start, undefined, { ...previous.attrs, sect: null });
        }
        if (marks) tr.ensureMarks(marks);
        dispatch(tr.scrollIntoView());
      }),
  );
};

const NO_LIST = (attrs: Attrs): Attrs => ({
  // Numbering that comes from the style has to be switched off explicitly.
  list: attrs.listFromStyle ? '0' : null,
  listFromStyle: false,
  level: 0,
  indent: null,
  firstLine: null,
});

export const removeList = setParagraph((a) => (isListed(a) ? NO_LIST(a) : {}));

export const outdentList: Command = (state, dispatch) => {
  let listed = false;
  eachParagraph(state, (node) => (listed ||= isListed(node.attrs)));
  if (!listed) return false;
  return setParagraph((a) => {
    if (!isListed(a)) return {};
    return a.level > 0 ? { level: a.level - 1, indent: null, firstLine: null } : NO_LIST(a);
  })(state, dispatch);
};

export const indentList: Command = (state, dispatch) => {
  let listed = false;
  eachParagraph(state, (node) => (listed ||= isListed(node.attrs)));
  if (!listed) return false;
  return setParagraph((a) =>
    isListed(a) ? { level: Math.min(8, a.level + 1), indent: null, firstLine: null } : {},
  )(state, dispatch);
};

/** Backspace at the start of a list item or indented paragraph removes that first. */
export const backspace: Command = (state, dispatch) => {
  const { $from, empty } = state.selection;
  if (!empty || $from.parentOffset > 0 || $from.parent.type !== paragraph) return false;
  const attrs = $from.parent.attrs;
  if (isListed(attrs)) return removeList(state, dispatch);
  if (attrs.indent || attrs.firstLine) {
    return setParagraph(() => ({ indent: null, firstLine: null }))(state, dispatch);
  }
  return false;
};

export const changeIndent = (by: number): Command => {
  return (state, dispatch) => {
    if ((by > 0 ? indentList : outdentList)(state, dispatch)) return true;
    return setParagraph((a) => ({ indent: Math.max(0, (a.indent ?? 0) + by) || null }))(state, dispatch);
  };
};

export function insertTable(rows: number, columns: number): Command {
  return (state, dispatch) => {
    const width = Math.floor(600 / columns);
    const cell = () => schema.nodes.table_cell.create({ colwidth: [width] }, paragraph.create({ after: 0 }));
    const table = schema.nodes.table.create(
      null,
      Array.from({ length: rows }, () =>
        schema.nodes.table_row.create(null, Array.from({ length: columns }, cell)),
      ),
    );
    const { $from } = state.selection;
    const tr = state.tr;
    if ($from.parent.type === paragraph && $from.parent.childCount === 0) {
      // Keep a paragraph after the table, so that typing can continue there.
      const at = $from.before();
      tr.insert(at, table).setSelection(TextSelection.near(tr.doc.resolve(at + 3)));
    } else {
      const at = $from.after($from.depth || 1);
      tr.insert(at, [table, paragraph.create()]).setSelection(TextSelection.near(tr.doc.resolve(at + 3)));
    }
    dispatch?.(tr.scrollIntoView());
    return true;
  };
}

export const inTable = (state: EditorState) => {
  if (state.selection instanceof CellSelection) return true;
  const { $from } = state.selection;
  for (let d = $from.depth; d > 0; d--) if ($from.node(d).type.spec.tableRole === 'cell') return true;
  return false;
};

/** The whole range of the link around the cursor. */
export function linkRange(state: EditorState): { from: number; to: number; href: string } | null {
  const { $from } = state.selection;
  const link = schema.marks.link;
  const { parent } = $from;
  const start = $from.start();
  const runs: { from: number; to: number; href: string }[] = [];
  parent.forEach((child, offset) => {
    const mark = link.isInSet(child.marks);
    if (!mark) return;
    const last = runs.at(-1);
    if (last && last.to === start + offset && last.href === mark.attrs.href) last.to += child.nodeSize;
    else runs.push({ from: start + offset, to: start + offset + child.nodeSize, href: mark.attrs.href });
  });
  return runs.find((r) => r.from <= $from.pos && $from.pos <= r.to) ?? null;
}

export function countWords(doc: PMNode): { words: number; characters: number } {
  let words = 0;
  let characters = 0;
  doc.descendants((node) => {
    if (!node.isTextblock) return !node.isAtom;
    const text = node.textBetween(0, node.content.size, undefined, ' ');
    words += text.match(/[^\s\ufffc]+/gu)?.length ?? 0;
    characters += [...text].length;
    return false;
  });
  return { words, characters };
}
