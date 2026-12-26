import { baseKeymap, chainCommands, exitCode, selectAll } from 'prosemirror-commands';
import { dropCursor } from 'prosemirror-dropcursor';
import { gapCursor } from 'prosemirror-gapcursor';
import { history, redo, redoDepth, undo, undoDepth } from 'prosemirror-history';
import { keymap } from 'prosemirror-keymap';
import { DOMParser, DOMSerializer, Fragment, Slice, type Mark, type Node as PMNode } from 'prosemirror-model';
import {
  EditorState,
  NodeSelection,
  TextSelection,
  type Command as PMCommand,
  type Transaction,
} from 'prosemirror-state';
import { columnResizing, goToNextCell, tableEditing } from 'prosemirror-tables';
import { EditorView, type NodeView } from 'prosemirror-view';
import { app, type Editor, type Tab } from '$lib/app.svelte';
import { feedback } from '$lib/feedback.svelte';
import { asError, ipc, mediaUrl } from '$lib/ipc';
import { settings } from '$lib/settings.svelte';
import type { Command } from '$lib/shortcuts';
import type { ImageRef, Opened, PageSize } from '$lib/types';
import * as cmd from './commands';
import { defaultLevels, isListed, numberingPlugin } from './numbering';
import { renderPrint } from './print';
import { fromModel, schema, toModel } from './schema';
import { searchPlugin } from './search';
import { buildContents, hasContents } from './toc';
import type { HeaderFooter, Lists, PageSetup, StyleInfo, WriterFile } from './types';

/** Marks clipboard data made by this run, so that outside pages cannot supply raw document XML. */
const RUN = crypto.randomUUID();

export interface SelectionInfo {
  bold: boolean;
  italic: boolean;
  underline: boolean;
  strike: boolean;
  vert: string | null;
  color: string | null;
  highlight: string | null;
  font: string;
  size: number;
  style: string;
  align: string;
  line: number | null;
  before: number | null;
  after: number | null;
  indent: number | null;
  firstLine: number | null;
  list: 'bullet' | 'ordered' | null;
  inTable: boolean;
  image: { width: number; height: number; alt: string; pos: number } | null;
  empty: boolean;
  canUndo: boolean;
  canRedo: boolean;
}

export class WriterEditor implements Editor {
  readonly tab: Tab;
  state: EditorState;
  view: EditorView | null = null;
  scrollTop = 0;
  styles: StyleInfo[];
  defaultStyle: string;
  lists: Lists;
  sections: number;
  page = $state.raw<PageSetup>(null!);
  header = $state.raw<HeaderFooter>(null!);
  footer = $state.raw<HeaderFooter>(null!);
  zoom = $state(1);
  findOpen = $state(false);
  replaceOpen = $state(false);
  linkOpen = $state(false);
  headerOpen = $state(false);
  pageOpen = $state(false);
  info = $state.raw<SelectionInfo>(null!);
  words = $state.raw({ words: 0, characters: 0 });
  hasContents = $state(false);
  /** Changes with every transaction, for anything that reads `state`. */
  version = $state(0);
  #countTimer: ReturnType<typeof setTimeout> | undefined;
  #listCounter = 0;

  constructor(tab: Tab, file: WriterFile) {
    this.tab = tab;
    this.styles = file.styles;
    this.defaultStyle = file.defaultStyle;
    this.lists = file.lists;
    this.sections = file.sections;
    this.page = file.page;
    this.header = file.header;
    this.footer = file.footer;
    this.state = EditorState.create({ doc: fromModel(file.doc, tab.id), plugins: this.#plugins() });
    this.info = this.#readSelection();
    this.words = cmd.countWords(this.state.doc);
    this.hasContents = hasContents(this.state.doc);
  }

  #plugins() {
    const breakLine: PMCommand = chainCommands(exitCode, cmd.insertInline(schema.nodes.hard_break.create()));
    return [
      numberingPlugin(() => this.lists),
      searchPlugin(),
      history({ depth: 300 }),
      keymap({
        'Mod-z': undo,
        'Mod-y': redo,
        'Mod-Shift-z': redo,
        'Mod-b': () => this.toggle('bold'),
        'Mod-i': () => this.toggle('italic'),
        'Mod-u': () => this.toggle('underline'),
        'Mod-Shift-x': () => this.toggle('strike'),
        'Mod-l': () => this.setAlign('left'),
        'Mod-e': () => this.setAlign('center'),
        'Mod-r': () => this.setAlign('right'),
        'Mod-j': () => this.setAlign('justify'),
        'Mod-Shift-8': () => this.toggleList('bullet'),
        'Mod-Shift-7': () => this.toggleList('ordered'),
        'Mod-a': selectAll,
        'Mod-Enter': cmd.insertInline(schema.nodes.page_break.create()),
        'Shift-Enter': breakLine,
        Enter: cmd.enter,
        Backspace: cmd.backspace,
        Tab: chainCommands(goToNextCell(1), cmd.indentList, (state, dispatch) => {
          dispatch?.(state.tr.insertText('\t').scrollIntoView());
          return true;
        }),
        'Shift-Tab': chainCommands(goToNextCell(-1), cmd.outdentList, () => true),
      }),
      keymap(baseKeymap),
      dropCursor(),
      gapCursor(),
      columnResizing({ cellMinWidth: 24 }),
      tableEditing(),
    ];
  }

  mount(place: HTMLElement) {
    const serializer = clipboardSerializer(this.tab.id);
    this.view = new EditorView(place, {
      state: this.state,
      attributes: () => ({
        class: 'nex-doc',
        spellcheck: String(settings.values.spellcheck),
        'aria-label': 'Document text',
        role: 'textbox',
        'aria-multiline': 'true',
      }),
      dispatchTransaction: (tr) => this.dispatch(tr),
      clipboardSerializer: serializer,
      clipboardParser: clipboardParser,
      transformPastedHTML: flattenLists,
      transformPasted: (slice) => this.#adoptPasted(slice),
      handlePaste: (_, event) => this.#pasteImage(event),
      handleClick: (_, pos, event) => this.#followLink(pos, event),
      nodeViews: { image: (node, view, getPos) => new ImageView(node, view, getPos) },
    });
  }

  unmount() {
    this.view?.destroy();
    this.view = null;
  }

  dispose() {
    clearTimeout(this.#countTimer);
    this.unmount();
  }

  dispatch(tr: Transaction) {
    this.state = this.state.apply(tr);
    this.view?.updateState(this.state);
    this.info = this.#readSelection();
    this.version++;
    if (tr.docChanged) {
      this.tab.touch();
      clearTimeout(this.#countTimer);
      this.#countTimer = setTimeout(() => {
        this.words = cmd.countWords(this.state.doc);
        this.hasContents = hasContents(this.state.doc);
      }, 250);
    }
  }

  run(command: PMCommand): boolean {
    const done = command(this.state, (tr) => this.dispatch(tr), this.view ?? undefined);
    this.view?.focus();
    return done;
  }

  styleOf(id: string | null): StyleInfo | undefined {
    return (
      this.styles.find((s) => s.id === (id ?? this.defaultStyle)) ??
      this.styles.find((s) => s.id === this.defaultStyle)
    );
  }

  #activeMarks(): readonly Mark[] {
    const { state } = this;
    if (state.storedMarks) return state.storedMarks;
    const { $from: start, from, to, empty } = state.selection;
    if (empty) return start.marks();
    let found: readonly Mark[] | null = null;
    state.doc.nodesBetween(from, to, (node) => {
      if (node.isText && !found) found = node.marks;
      return !found;
    });
    return found ?? start.marks();
  }

  #readSelection(): SelectionInfo {
    const { state } = this;
    const { selection } = state;
    const marks = this.#activeMarks();
    const mark = (name: string) => marks.find((m) => m.type.name === name);
    let paragraph: PMNode | null = null;
    cmd.eachParagraph(state, (node) => (paragraph ??= node));
    const attrs = (paragraph as PMNode | null)?.attrs ?? {};
    const style = this.styleOf(attrs.style);
    const level = isListed(attrs) ? this.lists[attrs.list]?.[attrs.level] : undefined;
    const image =
      selection instanceof NodeSelection && selection.node.type.name === 'image' ? selection.node : null;
    return {
      bold: mark('bold')?.attrs.on ?? style?.bold ?? false,
      italic: mark('italic')?.attrs.on ?? style?.italic ?? false,
      underline: mark('underline') ? mark('underline')?.attrs.style !== 'none' : (style?.underline ?? false),
      strike: Boolean(mark('strike')),
      vert: mark('vert')?.attrs.align ?? null,
      color: mark('color')?.attrs.color ?? style?.color ?? null,
      highlight: mark('highlight')?.attrs.color ?? null,
      font: mark('font')?.attrs.family ?? style?.font ?? 'Calibri',
      size: mark('size')?.attrs.size ?? style?.size ?? 11,
      style: style?.id ?? '',
      align: attrs.align ?? style?.align ?? 'left',
      line: attrs.line ?? style?.line ?? 1,
      before: attrs.before ?? style?.before ?? 0,
      after: attrs.after ?? style?.after ?? 0,
      indent: attrs.indent ?? style?.indent ?? 0,
      firstLine: attrs.firstLine ?? style?.firstLine ?? 0,
      list: level ? (level.format === 'bullet' ? 'bullet' : 'ordered') : null,
      inTable: cmd.inTable(state),
      image: image
        ? { width: image.attrs.width, height: image.attrs.height, alt: image.attrs.alt, pos: selection.from }
        : null,
      empty: selection.empty,
      canUndo: undoDepth(state) > 0,
      canRedo: redoDepth(state) > 0,
    };
  }

  undo = () => void this.run(undo);
  redo = () => void this.run(redo);

  toggle(kind: 'bold' | 'italic' | 'underline' | 'strike'): boolean {
    const on = !this.info[kind];
    const type = schema.marks[kind];
    const inherited = kind === 'strike' ? false : (this.styleOf(this.info.style)?.[kind] ?? false);
    // Turning off something the style provides needs an explicit "off".
    const off = kind === 'underline' ? { style: 'none' } : { on: false };
    const attrs = on === inherited ? null : on ? {} : off;
    return this.run(cmd.setMark(type, attrs));
  }

  toggleVert(align: 'superscript' | 'subscript') {
    this.run(cmd.setMark(schema.marks.vert, this.info.vert === align ? null : { align }));
  }

  setColor = (color: string | null) => this.run(cmd.setMark(schema.marks.color, color ? { color } : null));
  setHighlight = (color: string | null) =>
    this.run(cmd.setMark(schema.marks.highlight, color ? { color } : null));
  setFont = (family: string) => this.run(cmd.setMark(schema.marks.font, { family }));

  setSize(value: number) {
    const size = Math.round(Math.min(400, Math.max(1, value)) * 2) / 2;
    if (Number.isFinite(size)) this.run(cmd.setMark(schema.marks.size, { size }));
  }

  stepSize(direction: 1 | -1) {
    const sizes = [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 32, 36, 48, 72, 96];
    const now = this.info.size;
    const next = direction > 0 ? sizes.find((s) => s > now) : sizes.findLast((s) => s < now);
    this.setSize(next ?? now + direction * 8);
  }

  setAlign(align: string): boolean {
    return this.run(cmd.setParagraph(() => ({ align })));
  }

  setStyle(id: string) {
    this.run(cmd.setParagraph(() => ({ style: id === this.defaultStyle ? null : id })));
  }

  setSpacing = (change: Record<string, number | null>) => void this.run(cmd.setParagraph(() => change));

  #newList(kind: 'bullet' | 'ordered'): string {
    let id: string;
    do id = `n${++this.#listCounter}`;
    while (this.lists[id]);
    this.lists[id] = defaultLevels(kind);
    return id;
  }

  #kindOf(attrs: Record<string, unknown>): 'bullet' | 'ordered' | null {
    if (!isListed(attrs)) return null;
    const level = this.lists[attrs.list as string]?.[attrs.level as number];
    return level ? (level.format === 'bullet' ? 'bullet' : 'ordered') : null;
  }

  toggleList(kind: 'bullet' | 'ordered'): boolean {
    let all = true;
    let first: number | null = null;
    cmd.eachParagraph(this.state, (node, pos) => {
      first ??= pos;
      all &&= this.#kindOf(node.attrs) === kind;
    });
    if (all) return this.run(cmd.removeList);
    // Continue the list just above, if it is the same kind.
    const before = this.state.doc.resolve(first ?? 0).nodeBefore;
    const id =
      before?.type.name === 'paragraph' && this.#kindOf(before.attrs) === kind
        ? (before.attrs.list as string)
        : this.#newList(kind);
    return this.run(
      cmd.setParagraph((a) => ({
        list: id,
        level: isListed(a) ? a.level : 0,
        listFromStyle: false,
        indent: null,
        firstLine: null,
      })),
    );
  }

  restartList() {
    const at = this.state.selection.$from;
    const old = at.parent.attrs.list as string;
    if (this.info.list !== 'ordered') return;
    const id = this.#newList('ordered');
    this.lists[id] = structuredClone(this.lists[old]);
    const tr = this.state.tr;
    const start = at.before();
    let running = true;
    this.state.doc.descendants((node, pos) => {
      if (pos >= start && node.type.name === 'paragraph' && running) {
        if (node.attrs.list === old) tr.setNodeMarkup(pos, undefined, { ...node.attrs, list: id });
        else if (isListed(node.attrs)) running = false;
      }
      return !node.isAtom;
    });
    this.dispatch(tr);
  }

  // Images

  async insertImage() {
    try {
      const image = await ipc.pickImage(this.tab.id);
      if (image) this.#placeImage(image);
    } catch (error) {
      app.fail(error);
    }
  }

  #placeImage(ref: ImageRef) {
    const room = ((this.page.width - this.page.left - this.page.right) / 25.4) * 72;
    const natural = ref.width * 0.75;
    const scale = Math.min(1, room / natural);
    const node = schema.nodes.image.create({
      media: ref.media,
      doc: this.tab.id,
      width: Math.round(natural * scale * 100) / 100,
      height: Math.round(ref.height * 0.75 * scale * 100) / 100,
    });
    this.run(cmd.insertInline(node));
  }

  #pasteImage(event: ClipboardEvent): boolean {
    const data = event.clipboardData;
    const file = [...(data?.files ?? [])].find((f) => f.type.startsWith('image/'));
    // Office puts a picture beside the text; the text is what the user copied.
    if (!file || data?.types.includes('text/html')) return false;
    void (async () => {
      try {
        this.#placeImage(await ipc.addImage(this.tab.id, await file.arrayBuffer()));
      } catch (error) {
        app.fail(error);
      }
    })();
    return true;
  }

  setImage(change: { width?: number; height?: number; alt?: string }) {
    const image = this.info.image;
    const node = image && this.state.doc.nodeAt(image.pos);
    if (!image || !node) return;
    const tr = this.state.tr.setNodeMarkup(image.pos, undefined, { ...node.attrs, ...change });
    this.dispatch(tr.setSelection(NodeSelection.create(tr.doc, image.pos)));
  }

  // Pasting

  /** Makes pasted content belong to this document. */
  #adoptPasted(slice: Slice): Slice {
    /* eslint-disable svelte/prefer-svelte-reactivity -- local lookups, never shown */
    const lists = new Map<string, string>();
    const headings = new Map(this.styles.map((s) => [s.name.toLowerCase(), s.id]));
    const known = new Set(this.styles.map((s) => s.id));
    /* eslint-enable svelte/prefer-svelte-reactivity */
    const visit = (fragment: Fragment): Fragment => {
      const out: PMNode[] = [];
      fragment.forEach((node) => {
        if (node.type.name === 'image' && node.attrs.doc !== this.tab.id) {
          void this.#copyImage(node.attrs.doc, node.attrs.media);
          out.push(node.type.create({ ...node.attrs, xml: null, floating: false }, null, node.marks));
          return;
        }
        if (node.type.name !== 'paragraph') {
          out.push(node.isText ? node : node.copy(visit(node.content)));
          return;
        }
        const attrs = { ...node.attrs };
        const list = attrs.list as string | null;
        if (list?.startsWith('paste-')) {
          if (!lists.has(list))
            lists.set(list, this.#newList(list.includes('ordered') ? 'ordered' : 'bullet'));
          attrs.list = lists.get(list);
        } else if (list && list !== '0' && !this.lists[list]) {
          attrs.list = null;
        }
        if (attrs.style && !known.has(attrs.style)) {
          const level = /^Heading([1-6])$/.exec(attrs.style)?.[1];
          attrs.style =
            (level && headings.get(`heading ${level}`)) ??
            headings.get(String(attrs.style).toLowerCase()) ??
            null;
        }
        // Pasting must not duplicate a section break.
        attrs.sect = null;
        out.push(node.type.create(attrs, visit(node.content), node.marks));
      });
      return Fragment.fromArray(out);
    };
    return new Slice(visit(slice.content), slice.openStart, slice.openEnd);
  }

  async #copyImage(from: string, media: string) {
    try {
      const copy = await ipc.copyImage(from, media, this.tab.id);
      const tr = this.state.tr;
      this.state.doc.descendants((node, pos) => {
        if (node.type.name === 'image' && node.attrs.doc === from && node.attrs.media === media) {
          tr.setNodeMarkup(pos, undefined, { ...node.attrs, doc: this.tab.id, media: copy.media });
        }
      });
      this.dispatch(tr.setMeta('addToHistory', false));
    } catch (error) {
      app.fail(error);
    }
  }

  // Links and contents

  #followLink(pos: number, event: MouseEvent): boolean {
    if (!event.ctrlKey) return false;
    const mark = schema.marks.link.isInSet(this.state.doc.resolve(pos).marks());
    if (!mark) return false;
    const href = mark.attrs.href as string;
    if (href.startsWith('#')) this.goToBookmark(href.slice(1));
    else ipc.openLink(href).catch((e) => feedback.toast(asError(e).message, 'error'));
    return true;
  }

  goToBookmark(name: string) {
    let target: number | null = null;
    this.state.doc.descendants((node, pos) => {
      if (node.type.name === 'opaque' && node.attrs.xml.includes(`w:name="${name}"`)) target ??= pos;
      return target === null;
    });
    if (target === null) {
      feedback.toast('The place this link points to is not in the document.', 'warning');
      return;
    }
    this.dispatch(
      this.state.tr.setSelection(TextSelection.near(this.state.doc.resolve(target))).scrollIntoView(),
    );
    this.view?.focus();
  }

  setLink(href: string, text: string) {
    const existing = cmd.linkRange(this.state);
    const { from, to } = existing ?? this.state.selection;
    const mark = schema.marks.link.create({ href });
    const tr = this.state.tr;
    const label = text || href;
    if (from === to || label !== this.state.doc.textBetween(from, to)) {
      const marks = mark.addToSet(
        this.state.doc
          .resolve(from)
          .marks()
          .filter((m) => m.type !== mark.type),
      );
      tr.replaceWith(from, to, schema.text(label, marks));
    } else {
      tr.removeMark(from, to, schema.marks.link).addMark(from, to, mark);
    }
    this.dispatch(tr);
    this.view?.focus();
  }

  removeLink() {
    const range = cmd.linkRange(this.state);
    if (range) this.dispatch(this.state.tr.removeMark(range.from, range.to, schema.marks.link));
    this.view?.focus();
  }

  updateContents() {
    const tr = buildContents(this.state, this.styles);
    if (tr) this.dispatch(tr);
    else feedback.toast('Add headings first: choose Heading 1, 2 or 3 in the Home tab.', 'warning');
    this.view?.focus();
  }

  // Page

  setPage(page: PageSetup) {
    this.page = page;
    this.tab.touch();
  }

  setHeaderFooter(which: 'header' | 'footer', paragraphs: HeaderFooter['paragraphs']) {
    this[which] = { paragraphs, complex: false, changed: true };
    this.tab.touch();
  }

  // Editor interface

  content(): WriterFile {
    return {
      doc: toModel(this.state.doc),
      page: this.page,
      header: this.header,
      footer: this.footer,
      styles: [],
      defaultStyle: this.defaultStyle,
      lists: this.lists,
      sections: this.sections,
    };
  }

  async preparePrint(root: HTMLElement): Promise<PageSize> {
    return renderPrint(root, {
      doc: this.state.doc,
      page: this.page,
      header: this.header,
      footer: this.footer,
      styles: this.styles,
      defaultStyle: this.defaultStyle,
      lists: this.lists,
    });
  }

  openFind(replace: boolean) {
    this.findOpen = true;
    this.replaceOpen = replace;
  }

  commands(): Command[] {
    const group = 'Writer';
    return [
      { id: 'w-find', title: 'Find', group, shortcut: 'Ctrl+F', run: () => this.openFind(false) },
      { id: 'w-replace', title: 'Replace', group, shortcut: 'Ctrl+H', run: () => this.openFind(true) },
      {
        id: 'w-link',
        title: 'Insert link',
        group,
        shortcut: 'Ctrl+Shift+K',
        run: () => (this.linkOpen = true),
      },
      { id: 'w-image', title: 'Insert image', group, run: () => void this.insertImage() },
      {
        id: 'w-table',
        title: 'Insert table, 3 by 3',
        group,
        run: () => void this.run(cmd.insertTable(3, 3)),
      },
      { id: 'w-toc', title: 'Insert or update contents', group, run: () => this.updateContents() },
      { id: 'w-header', title: 'Header and footer', group, run: () => (this.headerOpen = true) },
      { id: 'w-page', title: 'Page setup', group, run: () => (this.pageOpen = true) },
      { id: 'w-clear', title: 'Clear formatting', group, run: () => void this.run(cmd.clearFormatting) },
    ];
  }
}

export function create(tab: Tab, opened: Opened, template?: string): Promise<WriterEditor> {
  const file = opened.content as WriterFile;
  return (async () => {
    if (template) {
      const { applyTemplate } = await import('./templates');
      applyTemplate(file, template);
    }
    return new WriterEditor(tab, file);
  })();
}

/** Copies carry the exact attributes for pasting back into NexOffice. */
function clipboardSerializer(doc: string): DOMSerializer {
  const nodes = DOMSerializer.nodesFromSchema(schema);
  const base = DOMSerializer.fromSchema(schema);
  const exact = Object.fromEntries(
    Object.entries(nodes).map(([name, toDOM]) => [
      name,
      name === 'text'
        ? toDOM
        : (node: PMNode) => {
            const spec = toDOM(node);
            if (!Array.isArray(spec)) return spec;
            const attrs = {
              'data-nex': RUN,
              'data-attrs': JSON.stringify(node.attrs),
              'data-type': name,
              'data-doc': doc,
            };
            const [tag, second, ...rest] = spec as [string, unknown, ...unknown[]];
            const has =
              second && typeof second === 'object' && !Array.isArray(second) && !('nodeType' in second);
            return [
              tag,
              { ...(has ? (second as object) : {}), ...attrs },
              ...(has ? rest : second === undefined ? [] : [second, ...rest]),
            ] as never;
          },
    ]),
  );
  return new DOMSerializer(exact as never, base.marks);
}

const clipboardParser = (() => {
  const base = DOMParser.fromSchema(schema);
  const exact = Object.values(schema.nodes)
    .filter((type) => type.name !== 'doc' && type.name !== 'text')
    .map((type) => ({
      tag: `[data-nex="${RUN}"][data-type="${type.name}"]`,
      node: type.name,
      priority: 100,
      getAttrs: (el: HTMLElement) => {
        try {
          return JSON.parse(el.dataset.attrs ?? '{}');
        } catch {
          return false as const;
        }
      },
    }));
  return new DOMParser(schema, [...exact, ...base.rules]);
})();

/** Turns nested HTML lists into the flat list paragraphs the document uses. */
export function flattenLists(html: string): string {
  if (!/<(ul|ol)\b/i.test(html)) return html;
  const doc = new window.DOMParser().parseFromString(html, 'text/html');
  let counter = 0;
  const flatten = (list: Element, level: number, id: string): Element[] => {
    const out: Element[] = [];
    for (const item of [...list.children]) {
      if (/^(UL|OL)$/.test(item.tagName)) {
        out.push(...flatten(item, level + 1, id));
        continue;
      }
      const p = doc.createElement('p');
      p.dataset.list = id;
      p.dataset.level = String(Math.min(8, level));
      const nested: Element[] = [];
      for (const child of [...item.childNodes]) {
        if (/^(UL|OL)$/.test(child.nodeName)) {
          nested.push(...flatten(child as Element, level + 1, id));
        } else if (child.nodeName === 'P' || child.nodeName === 'DIV') {
          if (p.childNodes.length) p.append(doc.createElement('br'));
          p.append(...child.childNodes);
        } else {
          p.append(child);
        }
      }
      out.push(p, ...nested);
    }
    return out;
  };
  for (const list of doc.querySelectorAll('ul, ol')) {
    if (!list.isConnected || list.parentElement?.closest('ul, ol')) continue;
    const id = `paste-${++counter}-${list.tagName === 'OL' ? 'ordered' : 'bullet'}`;
    list.replaceWith(...flatten(list, 0, id));
  }
  return doc.body.innerHTML;
}

/** An image with a corner handle for resizing. */
class ImageView implements NodeView {
  dom: HTMLSpanElement;
  #image: HTMLImageElement;
  #node: PMNode;

  constructor(node: PMNode, view: EditorView, getPos: () => number | undefined) {
    this.#node = node;
    this.dom = document.createElement('span');
    this.dom.className = 'image';
    this.#image = document.createElement('img');
    const handle = document.createElement('span');
    handle.className = 'handle';
    this.dom.append(this.#image, handle);
    this.#show();
    handle.addEventListener('pointerdown', (start) => {
      start.preventDefault();
      start.stopPropagation();
      handle.setPointerCapture(start.pointerId);
      const box = this.#image.getBoundingClientRect();
      const { width, height } = this.#node.attrs;
      let scale = 1;
      const move = (e: PointerEvent) => {
        scale = Math.max(0.05, (box.width + e.clientX - start.clientX) / box.width);
        this.#image.style.width = `${width * scale}pt`;
        this.#image.style.height = `${height * scale}pt`;
      };
      const end = () => {
        handle.removeEventListener('pointermove', move);
        handle.removeEventListener('pointerup', end);
        handle.removeEventListener('pointercancel', end);
        const pos = getPos();
        if (pos === undefined || scale === 1) return;
        const round = (n: number) => Math.round(n * 100) / 100;
        const attrs = { ...this.#node.attrs, width: round(width * scale), height: round(height * scale) };
        const tr = view.state.tr.setNodeMarkup(pos, undefined, attrs);
        view.dispatch(tr.setSelection(NodeSelection.create(tr.doc, pos)));
      };
      handle.addEventListener('pointermove', move);
      handle.addEventListener('pointerup', end);
      handle.addEventListener('pointercancel', end);
    });
  }

  #show() {
    const { doc, media, alt, width, height } = this.#node.attrs;
    const src = mediaUrl(doc, media);
    if (this.#image.src !== src) this.#image.src = src;
    this.#image.alt = alt;
    this.#image.style.width = `${width}pt`;
    this.#image.style.height = `${height}pt`;
  }

  update(node: PMNode) {
    if (node.type !== this.#node.type) return false;
    this.#node = node;
    this.#show();
    return true;
  }

  selectNode() {
    this.dom.classList.add('selected');
  }

  deselectNode() {
    this.dom.classList.remove('selected');
  }

  stopEvent(event: Event) {
    return event.type.startsWith('pointer') || (event.target as Element).className === 'handle';
  }

  ignoreMutation() {
    return true;
  }
}
