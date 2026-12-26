import type { Attrs, Node as PMNode } from 'prosemirror-model';
import { Plugin } from 'prosemirror-state';
import { Decoration, DecorationSet } from 'prosemirror-view';
import type { ListLevel, Lists } from './types';

const LEVEL_STEP = 18;

export function defaultLevels(kind: 'bullet' | 'ordered'): ListLevel[] {
  const bullets = ['•', '◦', '▪'];
  const formats = ['decimal', 'lowerLetter', 'lowerRoman'];
  return Array.from({ length: 9 }, (_, i) => ({
    format: kind === 'bullet' ? 'bullet' : formats[i % 3],
    text: kind === 'bullet' ? bullets[i % 3] : `%${i + 1}.`,
    start: 1,
    indent: LEVEL_STEP * (i + 1) + 18,
    hanging: LEVEL_STEP,
  }));
}

export function formatNumber(value: number, format: string): string {
  if (value < 1 || format === 'decimal') return String(value);
  if (format === 'lowerLetter' || format === 'upperLetter') {
    // Office repeats the letter after z: aa, bb, cc.
    const letter = String.fromCharCode(97 + ((value - 1) % 26)).repeat(Math.floor((value - 1) / 26) + 1);
    return format === 'upperLetter' ? letter.toUpperCase() : letter;
  }
  if (format === 'lowerRoman' || format === 'upperRoman') {
    const table: [number, string][] = [
      [1000, 'm'],
      [900, 'cm'],
      [500, 'd'],
      [400, 'cd'],
      [100, 'c'],
      [90, 'xc'],
      [50, 'l'],
      [40, 'xl'],
      [10, 'x'],
      [9, 'ix'],
      [5, 'v'],
      [4, 'iv'],
      [1, 'i'],
    ];
    let rest = Math.min(value, 3999);
    let out = '';
    for (const [n, s] of table) {
      while (rest >= n) {
        out += s;
        rest -= n;
      }
    }
    return format === 'upperRoman' ? out.toUpperCase() : out;
  }
  return String(value);
}

export interface Marker {
  pos: number;
  size: number;
  text: string;
  indent: number;
  hanging: number;
}

export const isListed = (attrs: Attrs) => Boolean(attrs.list) && attrs.list !== '0';

/** Works out the marker of every list paragraph, in document order. */
export function markers(doc: PMNode, lists: Lists): Marker[] {
  const counters = new Map<string, number[]>();
  const out: Marker[] = [];
  doc.descendants((node, pos) => {
    if (node.type.name !== 'paragraph') return !node.isAtom;
    const { list, level: at } = node.attrs;
    const levels = lists[list];
    const level = levels?.[at];
    if (!isListed(node.attrs) || !level) return false;
    let counts = counters.get(list);
    if (!counts) counters.set(list, (counts = []));
    for (let i = 0; i <= at; i++) counts[i] ??= (levels[i]?.start ?? 1) - (i === at ? 1 : 0);
    counts[at]++;
    counts.length = at + 1;
    const text =
      level.format === 'bullet'
        ? level.text
        : level.format === 'none'
          ? ''
          : level.text.replace(/%([1-9])/g, (_, d: string) => {
              const i = Number(d) - 1;
              return formatNumber(counts[i] ?? 1, levels[i]?.format ?? 'decimal');
            });
    const first = node.attrs.firstLine;
    out.push({
      pos,
      size: node.nodeSize,
      text,
      indent: node.attrs.indent ?? level.indent,
      hanging: first != null && first < 0 ? -first : level.hanging,
    });
    return false;
  });
  return out;
}

export const markerStyle = (m: Marker) =>
  `margin-left:${m.indent}pt;text-indent:-${m.hanging}pt;--hang:${m.hanging}pt`;

export function numberingPlugin(lists: () => Lists): Plugin<DecorationSet> {
  const build = (doc: PMNode) =>
    DecorationSet.create(
      doc,
      markers(doc, lists()).map((m) =>
        Decoration.node(m.pos, m.pos + m.size, { 'data-marker': m.text, style: markerStyle(m) }),
      ),
    );
  const plugin: Plugin<DecorationSet> = new Plugin({
    state: {
      init: (_, state) => build(state.doc),
      apply: (tr, old) => (tr.docChanged || tr.getMeta('lists') ? build(tr.doc) : old),
    },
    props: { decorations: (state) => plugin.getState(state) },
  });
  return plugin;
}
