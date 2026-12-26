import { baseKeymap, splitBlockAs } from 'prosemirror-commands';
import { history, redo, redoDepth, undo, undoDepth } from 'prosemirror-history';
import { keymap } from 'prosemirror-keymap';
import { Fragment, Slice } from 'prosemirror-model';
import { EditorState, Plugin, TextSelection, type Command, type Transaction } from 'prosemirror-state';
import { Decoration, DecorationSet, EditorView } from 'prosemirror-view';
import { settings } from '$lib/settings.svelte';
import {
  clipboardParser,
  clipboardSerializer,
  fromBody,
  isOwnCopy,
  makeSchema,
  toParagraph,
  toParagraphs,
  type TextSchema,
} from './schema';
import { clean, markers, PARA_KEYS, pick, type ParaChange, type RunChange } from './text';
import type { Level, Obj, Paragraph, ParaProps, Run, Theme } from './types';

interface Host {
  onchange(paragraphs: Paragraph[]): void;
  onselect(): void;
  onleave(): void;
}

/** Editing the text of one object, from the first click to leaving it. */
export class TextSession {
  readonly id: number;
  state: EditorState;
  view: EditorView | null = null;
  #schema: TextSchema;
  #host: Host;

  constructor(object: Obj, style: Level[], theme: Theme, host: Host) {
    this.id = object.id;
    this.#host = host;
    const schema = (this.#schema = makeSchema(style, theme));
    const split: Command = (state, dispatch) =>
      splitBlockAs((node) => ({ type: node.type, attrs: node.attrs }))(
        state,
        dispatch &&
          ((tr) => {
            const marks =
              state.storedMarks ??
              (state.selection.$from.parentOffset ? state.selection.$from.marks() : null);
            if (marks) tr.ensureMarks(marks);
            dispatch(tr.scrollIntoView());
          }),
      );
    const lineBreak: Command = (state, dispatch) => {
      const marks = state.storedMarks ?? state.selection.$from.marks();
      dispatch?.(
        state.tr
          .replaceSelectionWith(schema.nodes.hard_break.create(null, null, marks), false)
          .scrollIntoView(),
      );
      return true;
    };
    const level =
      (step: number): Command =>
      () => {
        this.paragraphs((p) => ({ level: Math.min(8, Math.max(0, p.level + step)) }));
        return true;
      };
    const leave: Command = () => {
      this.#host.onleave();
      return true;
    };
    this.state = EditorState.create({
      doc: fromBody(schema, object.text!),
      plugins: [
        history({ depth: 200 }),
        new Plugin({
          props: {
            decorations: (state) => {
              const marks = markers(toParagraphs(state.doc), style, theme);
              const out: Decoration[] = [];
              let index = 0;
              state.doc.forEach((node, pos) => {
                const mark = marks[index++];
                if (mark) {
                  out.push(
                    Decoration.node(pos, pos + node.nodeSize, { 'data-marker': mark.text, style: mark.css }),
                  );
                }
              });
              return DecorationSet.create(state.doc, out);
            },
          },
        }),
        keymap({
          'Mod-z': undo,
          'Mod-y': redo,
          'Mod-Shift-z': redo,
          'Mod-a': () => {
            this.selectAll();
            return true;
          },
          'Shift-Enter': lineBreak,
          Enter: split,
          Backspace: this.#removeBullet(style),
          Tab: level(1),
          'Shift-Tab': level(-1),
          Escape: leave,
        }),
        keymap(baseKeymap),
      ],
    });
  }

  /** Backspace at the start of a listed paragraph removes the bullet first. */
  #removeBullet(style: Level[]): Command {
    return (state) => {
      const { $from, empty } = state.selection;
      if (!empty || $from.parentOffset) return false;
      const p = toParagraph($from.parent);
      const bullet = p.bullet ?? style[p.level]?.para.bullet;
      if (!p.runs.length || !bullet || bullet.kind === 'none') return false;
      this.paragraphs(() => ({ bullet: { kind: 'none' }, margin: 0, indent: 0 }));
      return true;
    };
  }

  mount(place: HTMLElement) {
    this.view = new EditorView(place, {
      state: this.state,
      attributes: () => ({
        class: 'slide-text',
        role: 'textbox',
        'aria-multiline': 'true',
        'aria-label': 'Slide text',
        spellcheck: String(settings.values.spellcheck),
      }),
      dispatchTransaction: (tr) => this.dispatch(tr),
      clipboardSerializer: clipboardSerializer(this.#schema),
      clipboardParser: clipboardParser(this.#schema),
      handlePaste: (_, event) => {
        const data = event.clipboardData;
        if (!data || isOwnCopy(data.getData('text/html'))) return false;
        const text = data.getData('text/plain');
        if (text) this.insert(text);
        return true;
      },
      handleDrop: () => true,
      handleTextInput: (view, from, to, text) => {
        // The first letters take the formatting the empty paragraph was given.
        const { $from } = view.state.selection;
        const end = $from.parent.attrs.end as Run | null;
        if ($from.parent.childCount || view.state.storedMarks || !end) return false;
        const mark = this.#mark({ ...end });
        this.dispatch(view.state.tr.replaceWith(from, to, this.#schema.text(text, mark)).scrollIntoView());
        return true;
      },
    });
    this.view.focus();
  }

  unmount() {
    this.view?.destroy();
    this.view = null;
  }

  dispatch(tr: Transaction) {
    this.state = this.state.apply(tr);
    this.view?.updateState(this.state);
    if (tr.docChanged) this.#host.onchange(toParagraphs(this.state.doc));
    this.#host.onselect();
  }

  #mark(run: Partial<Run> & RunChange) {
    const props = clean({ ...run }) as Partial<Run>;
    delete props.text;
    return Object.keys(props).length ? [this.#schema.marks.run.create({ run: props })] : [];
  }

  /** Plain text, one paragraph for each line, formatted like the place it goes to. */
  insert(text: string) {
    const { state } = this;
    const { $from } = state.selection;
    const marks =
      state.storedMarks ??
      ($from.parent.childCount ? $from.marks() : this.#mark($from.parent.attrs.end ?? {}));
    const paragraphs = text
      .replace(/\r\n?/g, '\n')
      .replace(/\n$/, '')
      .split('\n')
      .map((line) =>
        $from.parent.type.create($from.parent.attrs, line ? this.#schema.text(line, marks) : null),
      );
    this.dispatch(state.tr.replaceSelection(new Slice(Fragment.from(paragraphs), 1, 1)).scrollIntoView());
  }

  /** Puts the cursor at a position. */
  at(pos: number) {
    this.dispatch(this.state.tr.setSelection(TextSelection.near(this.state.doc.resolve(pos))));
  }

  /** Selects from the first to the last letter. Replacing that keeps pasted lines apart. */
  selectAll() {
    const { doc, tr } = this.state;
    this.dispatch(tr.setSelection(TextSelection.between(doc.resolve(0), doc.resolve(doc.content.size))));
  }

  get canUndo() {
    return undoDepth(this.state) > 0;
  }
  get canRedo() {
    return redoDepth(this.state) > 0;
  }
  undo = () => void undo(this.state, (tr) => this.dispatch(tr));
  redo = () => void redo(this.state, (tr) => this.dispatch(tr));

  get empty() {
    return this.state.selection.empty;
  }

  /** Paragraph and run at the start of the selection, for the toolbar. */
  current(): { paragraph: Paragraph; run: Partial<Run> } {
    const { $from, from, to, empty } = this.state.selection;
    let marks = this.state.storedMarks ?? $from.marks();
    if (!empty) {
      let found = false;
      this.state.doc.nodesBetween(from, to, (node) => {
        if (node.isText && !found) [marks, found] = [node.marks, true];
        return !found;
      });
    }
    const node = $from.depth ? $from.parent : this.state.doc.firstChild!;
    const run = marks[0]?.attrs.run ?? (node.childCount ? {} : (node.attrs.end ?? {}));
    return { paragraph: toParagraph(node), run };
  }

  runs(change: RunChange) {
    const { state } = this;
    const { from, to, empty, $from } = state.selection;
    const tr = state.tr;
    if (empty) {
      const now = state.storedMarks ?? $from.marks();
      const node = $from.parent;
      const end = node.childCount ? null : (node.attrs.end as Run | null);
      const run = { ...(end ?? {}), ...(now[0]?.attrs.run ?? {}), ...change };
      if (!node.childCount) {
        tr.setNodeMarkup($from.before(), undefined, { ...node.attrs, end: { text: '', ...clean(run) } });
      }
      tr.setStoredMarks(this.#mark(run));
    } else {
      state.doc.nodesBetween(from, to, (node, pos) => {
        if (node.type.name === 'token') {
          const run = clean({ ...node.attrs.run, ...change });
          tr.setNodeMarkup(pos, undefined, { run });
        } else if (node.isInline) {
          const [mark] = this.#mark({ ...node.marks[0]?.attrs.run, ...change });
          const range = [Math.max(from, pos), Math.min(to, pos + node.nodeSize)] as const;
          if (mark) tr.addMark(...range, mark);
          else tr.removeMark(...range, this.#schema.marks.run);
        }
      });
    }
    this.dispatch(tr);
    this.view?.focus();
  }

  paragraphs(change: (p: Paragraph) => ParaChange) {
    const { state } = this;
    const tr = state.tr;
    state.doc.nodesBetween(state.selection.from, state.selection.to, (node, pos) => {
      if (node.type.name !== 'paragraph') return true;
      const p = toParagraph(node);
      const next = clean({ ...p, ...change(p) }) as Paragraph;
      const props = pick(next as ParaProps, PARA_KEYS);
      tr.setNodeMarkup(pos, undefined, { ...node.attrs, level: next.level, props });
      return false;
    });
    if (state.storedMarks) tr.ensureMarks(state.storedMarks);
    this.dispatch(tr);
    this.view?.focus();
  }

  /** The range a link change applies to: the selection, or the whole link at the cursor. */
  linkRange(): { from: number; to: number; href: string } {
    const { $from, from, to, empty } = this.state.selection;
    const href = (this.current().run.link as string | undefined) ?? '';
    if (!empty || !href) return { from, to, href };
    const range = { from, to, href };
    $from.parent.forEach((child, offset) => {
      const start = $from.start() + offset;
      const end = start + child.nodeSize;
      if (child.marks[0]?.attrs.run.link === href && start <= from && end >= from) {
        Object.assign(range, { from: start, to: end });
      }
    });
    return range;
  }

  setLink(href: string | null, label: string) {
    const { from, to } = this.linkRange();
    const tr = this.state.tr;
    if (from === to) {
      if (!href) return;
      const run = { ...this.current().run, link: href };
      tr.insert(from, this.#schema.text(label || href, this.#mark(run)));
      // Text typed after the link is not part of it.
      tr.setStoredMarks(this.#mark({ ...run, link: undefined }));
      this.dispatch(tr);
    } else {
      this.dispatch(tr.setSelection(TextSelection.create(tr.doc, from, to)));
      this.runs({ link: href });
    }
    this.view?.focus();
  }
}
