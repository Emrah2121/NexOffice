import type { Node as PMNode } from 'prosemirror-model';
import { Plugin, PluginKey, TextSelection, type EditorState, type Transaction } from 'prosemirror-state';
import { Decoration, DecorationSet } from 'prosemirror-view';

export interface Query {
  text: string;
  matchCase: boolean;
  wholeWord: boolean;
}
export interface Match {
  from: number;
  to: number;
}
interface SearchState {
  query: Query;
  matches: Match[];
  current: number;
  decorations: DecorationSet;
}

const EMPTY: Query = { text: '', matchCase: false, wholeWord: false };
const LIMIT = 5000;

export function findMatches(doc: PMNode, query: Query): Match[] {
  if (!query.text) return [];
  const body = query.text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const pattern = new RegExp(
    query.wholeWord ? `(?<![\\p{L}\\p{N}_])${body}(?![\\p{L}\\p{N}_])` : body,
    query.matchCase ? 'gu' : 'giu',
  );
  const out: Match[] = [];
  doc.descendants((node, pos) => {
    if (!node.isTextblock) return !node.isAtom;
    // One character stands for each inline atom, so that offsets stay aligned.
    const text = node.textBetween(0, node.content.size, undefined, '\ufffc');
    for (const m of text.matchAll(pattern)) {
      if (out.length >= LIMIT) return false;
      out.push({ from: pos + 1 + m.index, to: pos + 1 + m.index + m[0].length });
    }
    return false;
  });
  return out;
}

const key = new PluginKey<SearchState>('search');

function make(doc: PMNode, query: Query, current: number): SearchState {
  const matches = findMatches(doc, query);
  const at = matches.length ? Math.min(Math.max(0, current), matches.length - 1) : -1;
  const decorations = DecorationSet.create(
    doc,
    matches.map((m, i) => Decoration.inline(m.from, m.to, { class: i === at ? 'found current' : 'found' })),
  );
  return { query, matches, current: at, decorations };
}

export const searchPlugin = () =>
  new Plugin<SearchState>({
    key,
    state: {
      init: (_, state) => make(state.doc, EMPTY, 0),
      apply(tr, old) {
        const next = tr.getMeta(key) as { query?: Query; current?: number } | undefined;
        if (!next && !tr.docChanged) return old;
        if (!next && !old.query.text) return { ...old, decorations: DecorationSet.empty };
        return make(tr.doc, next?.query ?? old.query, next?.current ?? old.current);
      },
    },
    props: { decorations: (state) => key.getState(state)?.decorations },
  });

export const searchState = (state: EditorState) => key.getState(state);

export function setQuery(state: EditorState, query: Query): Transaction {
  const matches = findMatches(state.doc, query);
  const next = matches.findIndex((m) => m.from >= state.selection.from);
  return state.tr.setMeta(key, { query, current: Math.max(0, next) });
}

export function step(state: EditorState, by: number): Transaction | null {
  const s = key.getState(state);
  if (!s?.matches.length) return null;
  const current = (s.current + by + s.matches.length) % s.matches.length;
  const match = s.matches[current];
  return state.tr
    .setMeta(key, { current })
    .setSelection(TextSelection.create(state.doc, match.from, match.to))
    .scrollIntoView();
}

function put(tr: Transaction, match: Match, text: string) {
  const from = tr.mapping.map(match.from);
  const to = tr.mapping.map(match.to);
  if (text) tr.replaceWith(from, to, tr.doc.type.schema.text(text, tr.doc.nodeAt(from)?.marks));
  else tr.delete(from, to);
}

export function replaceCurrent(state: EditorState, text: string): Transaction | null {
  const s = key.getState(state);
  if (!s || s.current < 0) return null;
  const tr = state.tr;
  put(tr, s.matches[s.current], text);
  // Continue after the replacement, even if it contains the search text again.
  const resume = tr.mapping.map(s.matches[s.current].to);
  const next = findMatches(tr.doc, s.query).findIndex((m) => m.from >= resume);
  return tr.setMeta(key, { current: Math.max(0, next) });
}

export function replaceAll(state: EditorState, text: string): { tr: Transaction; count: number } {
  const s = key.getState(state);
  const tr = state.tr;
  for (const match of s?.matches ?? []) put(tr, match, text);
  return { tr, count: s?.matches.length ?? 0 };
}
