import { flushSync, mount, unmount } from 'svelte';
import { app, type Editor, type Tab } from '$lib/app.svelte';
import { feedback } from '$lib/feedback.svelte';
import { ipc, mediaUrl } from '$lib/ipc';
import type { Command } from '$lib/shortcuts';
import type { ImageRef, Opened, PageSize } from '$lib/types';
import { bounds, union, type Box } from './geometry';
import { changeLayout, detach, newObjects } from './layouts';
import PrintView from './PrintView.svelte';
import { TextSession } from './session';
import {
  changeParagraphs,
  changeRuns,
  fitText,
  fontName,
  hasText,
  levelOf,
  over,
  PARA_KEYS,
  plainText,
  RUN_KEYS,
  type ParaChange,
  type RunChange,
} from './text';
import type {
  Align,
  Anchor,
  Bullet,
  Deck,
  Fill,
  Line,
  Look,
  Obj,
  Paragraph,
  ParaProps,
  Run,
  RunProps,
  Slide,
  TextBody,
  Theme,
} from './types';

interface Snapshot {
  slides: Slide[];
  themes: Theme[];
  at: string;
  selected: number[];
}

/** What the toolbar shows. */
export interface Format extends Required<Pick<RunProps, 'bold' | 'italic' | 'underline' | 'strike'>> {
  text: boolean;
  size: number;
  font: string;
  color: string;
  shift: number;
  align: Align;
  anchor: Anchor;
  list: 'bullet' | 'number' | null;
  level: number;
  line: number | null;
}

/** Copied objects stay here. The system clipboard only carries a reference and the plain text. */
interface Clip {
  key: string;
  doc: string;
  text: string;
  objects: Obj[];
  /** The same objects without ties to their presentation. */
  loose: Obj[];
  slide: string;
}
let clip: Clip | null = null;

const EMPTY_TEXT: TextBody = {
  paragraphs: [{ level: 0, runs: [] }],
  anchor: 'top',
  insets: [7.2, 3.6, 7.2, 3.6],
  wrap: true,
  fit: 'none',
  scale: 1,
  tighten: 0,
  turn: 0,
};
const LINE: Line = { color: 'dk1', width: 1.5, dash: 'solid' };

export class SlidesEditor implements Editor {
  readonly tab: Tab;
  readonly doc: string;
  readonly deck: Omit<Deck, 'slides' | 'themes'>;
  slides = $state.raw<Slide[]>([]);
  themes = $state.raw<Theme[]>([]);
  /** Key of the slide being edited. */
  current = $state('');
  selected = $state.raw<number[]>([]);
  /** The next drag on the slide draws this. */
  tool = $state<string | null>(null);
  /** Null fits the slide into the window. */
  zoom = $state<number | null>(null);
  linkOpen = $state(false);
  /** Index of the slide shown full screen. */
  showing = $state<number | null>(null);
  text = $state.raw<TextSession | null>(null);
  /** Changes with the cursor in a text. */
  version = $state(0);
  #undo = $state.raw<Snapshot[]>([]);
  #redo = $state.raw<Snapshot[]>([]);
  #merge: string | null = null;
  #keys = 0;
  #print: Record<string, unknown> | null = null;

  constructor(tab: Tab, deck: Deck) {
    this.tab = tab;
    this.doc = tab.id;
    const { slides, themes, ...rest } = deck;
    this.deck = rest;
    this.slides = slides;
    this.themes = themes;
    this.current = slides[0]?.key ?? '';
  }

  // What is shown

  readonly index = $derived(
    Math.max(
      0,
      this.slides.findIndex((s) => s.key === this.current),
    ),
  );
  readonly slide = $derived<Slide | undefined>(this.slides[this.index]);
  readonly objects = $derived(this.slide?.objects.filter((o) => this.selected.includes(o.id)) ?? []);
  /** The only selected object, if there is just one. */
  readonly object = $derived<Obj | null>(this.objects.length === 1 ? this.objects[0] : null);
  readonly view = $derived.by(() => ({ ...this.deck, themes: this.themes }));
  readonly theme = $derived.by(() => this.themes[this.deck.layouts[this.slide?.layout ?? 0]?.theme ?? 0]);
  readonly format = $derived.by<Format>(() => {
    void this.version;
    const object = this.objects.find((o) => o.text && o.kind === 'shape');
    const style = this.deck.styles[object?.style ?? this.deck.textStyle] ?? [];
    const first = object?.text?.paragraphs[0];
    const now = this.text?.current() ?? { paragraph: first, run: first?.runs[0] ?? first?.end ?? {} };
    const level = levelOf(style, now.paragraph?.level ?? 0);
    const run = over<RunProps>(now.run, level.run, RUN_KEYS);
    const para = over<ParaProps>(now.paragraph ?? {}, level.para, PARA_KEYS);
    const bullet = para.bullet?.kind;
    return {
      text: Boolean(object),
      bold: run.bold ?? false,
      italic: run.italic ?? false,
      underline: run.underline ?? false,
      strike: run.strike ?? false,
      size: Math.round((run.size ?? 18) * 10) / 10,
      font: fontName(run.font, this.theme),
      color: run.color ?? 'dk1',
      shift: run.shift ?? 0,
      align: para.align ?? 'left',
      anchor: object?.text?.anchor ?? 'top',
      list: bullet === 'char' ? 'bullet' : bullet === 'number' ? 'number' : null,
      level: now.paragraph?.level ?? 0,
      line: para.line && 'lines' in para.line ? para.line.lines : null,
    };
  });

  look(slide = this.slide): Look {
    return {
      doc: this.doc,
      theme: this.themes[this.deck.layouts[slide?.layout ?? 0].theme],
      styles: this.deck.styles,
      number: slide ? this.slides.indexOf(slide) + 1 : 1,
    };
  }

  // Changes and history

  /** Every change goes through here. Changes with the same `merge` in a row are undone together. */
  #commit(change: { slides?: Slide[]; themes?: Theme[] }, merge: string | null = null) {
    if (!merge || merge !== this.#merge) {
      const { slides, themes, current: at, selected } = this;
      this.#undo = [...this.#undo.slice(-199), { slides, themes, at, selected }];
    }
    this.#merge = merge;
    this.#redo = [];
    if (change.slides) this.slides = change.slides;
    if (change.themes) this.themes = change.themes;
    this.tab.touch();
  }

  #restore(from: 'undo' | 'redo') {
    const stack = from === 'undo' ? this.#undo : this.#redo;
    const last = stack.at(-1);
    if (!last) return;
    const now = { slides: this.slides, themes: this.themes, at: this.current, selected: this.selected };
    if (from === 'undo') [this.#undo, this.#redo] = [stack.slice(0, -1), [...this.#redo, now]];
    else [this.#redo, this.#undo] = [stack.slice(0, -1), [...this.#undo, now]];
    this.slides = last.slides;
    this.themes = last.themes;
    const at = last.slides.some((s) => s.key === this.current) ? this.current : last.at;
    this.current = last.slides.some((s) => s.key === at) ? at : (last.slides[0]?.key ?? '');
    const ids = this.slide?.objects.map((o) => o.id) ?? [];
    this.selected = last.selected.filter((id) => ids.includes(id));
    this.#merge = null;
    this.tab.touch();
  }

  readonly canUndo = $derived.by(() => {
    void this.version;
    return Boolean(this.text?.canUndo) || this.#undo.length > 0;
  });
  readonly canRedo = $derived.by(() => {
    void this.version;
    return Boolean(this.text?.canRedo) || this.#redo.length > 0;
  });
  undo = () => {
    if (this.text?.canUndo) this.text.undo();
    else {
      this.endText();
      this.#restore('undo');
    }
  };
  redo = () => {
    if (this.text?.canRedo) this.text.redo();
    else if (!this.text) this.#restore('redo');
  };

  updateSlide(change: (slide: Slide) => Slide, merge: string | null = null) {
    const at = this.slide;
    if (!at) return;
    const next = change(at);
    if (next !== at) this.#commit({ slides: this.slides.map((s) => (s === at ? next : s)) }, merge);
  }

  /** Changes the selected objects, or the given ones. */
  update(change: (object: Obj) => Obj, merge: string | null = null, ids = this.selected) {
    const look = this.look();
    this.updateSlide((slide) => {
      let changed = false;
      const objects = slide.objects.map((old) => {
        if (!ids.includes(old.id)) return old;
        let next = change(old);
        if (next === old) return old;
        changed = true;
        const shaped = next.w !== old.w || next.h !== old.h || next.shape !== old.shape;
        if (next.text !== old.text || (shaped && next.text)) next = fitText(next, look);
        return next;
      });
      return changed ? { ...slide, objects } : slide;
    }, merge);
  }

  // Slides

  /** A new presentation begins with a title slide, which is not a change to save. */
  start() {
    const slide = { key: this.#key(), layout: 0, hidden: false, fixed: true };
    this.slides = [{ ...slide, objects: newObjects(this.deck.layouts[0]) }];
    this.current = slide.key;
  }

  #key = () => `n${++this.#keys}`;

  go(index: number) {
    const slide = this.slides[Math.min(this.slides.length - 1, Math.max(0, index))];
    if (!slide || slide.key === this.current) return;
    this.endText();
    this.selected = [];
    this.current = slide.key;
  }

  addSlide(layout?: number) {
    this.endText();
    const now = this.slide?.layout;
    // After a title slide comes content. Otherwise the layout is repeated.
    const body = this.deck.layouts.findIndex(
      (l) => l.placeholders.length === 2 && l.placeholders.some((p) => p.placeholder?.kind === 'obj'),
    );
    const opening =
      now === undefined ||
      this.deck.layouts[now].placeholders.some((p) => p.placeholder?.kind === 'ctrTitle');
    const choice = layout ?? (opening && this.slides.length ? Math.max(0, body) : (now ?? 0));
    const slide: Slide = {
      key: this.#key(),
      layout: choice,
      hidden: false,
      fixed: true,
      objects: newObjects(this.deck.layouts[choice]),
    };
    this.#insertSlide(slide);
  }

  #insertSlide(slide: Slide) {
    const at = this.slides.length ? this.index + 1 : 0;
    this.#commit({ slides: this.slides.toSpliced(at, 0, slide) });
    this.current = slide.key;
    this.selected = [];
  }

  duplicateSlide() {
    this.endText();
    if (this.slide) this.#insertSlide({ ...this.slide, key: this.#key() });
  }

  deleteSlide() {
    this.endText();
    const at = this.index;
    if (!this.slide) return;
    const slides = this.slides.toSpliced(at, 1);
    this.#commit({ slides });
    this.selected = [];
    this.current = (slides[at] ?? slides[at - 1])?.key ?? '';
  }

  moveSlide(from: number, to: number) {
    if (from === to || !this.slides[from] || to < 0 || to >= this.slides.length) return;
    this.endText();
    const slides = this.slides.toSpliced(from, 1);
    slides.splice(to, 0, this.slides[from]);
    this.#commit({ slides });
  }

  toggleHidden = () => this.updateSlide((s) => ({ ...s, hidden: !s.hidden }));

  setLayout(index: number) {
    this.endText();
    this.selected = [];
    const deck = { ...this.view, slides: [] };
    const look = this.look();
    look.theme = this.themes[this.deck.layouts[index].theme];
    this.updateSlide((s) => {
      const next = changeLayout(s, index, deck);
      return {
        ...next,
        objects: next.objects.map((o) => (o.placeholder && hasText(o.text) ? fitText(o, look) : o)),
      };
    });
  }

  setBackground(fill: Fill | undefined, all = false) {
    const change = (s: Slide): Slide => {
      const next = { ...s, background: fill };
      if (!fill) delete next.background;
      return next;
    };
    if (all) this.#commit({ slides: this.slides.map(change) }, 'background-all');
    else this.updateSlide(change, `background-${this.current}`);
  }

  async setBackgroundImage() {
    try {
      const image = await ipc.pickImage(this.doc);
      if (image) this.setBackground({ kind: 'image', media: image.media });
    } catch (error) {
      app.fail(error);
    }
  }

  /** The theme is shared by all slides that use the same master. */
  setTheme(theme: Omit<Theme, 'part'>) {
    this.endText();
    const at = this.deck.layouts[this.slide?.layout ?? 0].theme;
    const themes = this.themes.map((t, i) => (i === at ? { ...structuredClone(theme), part: t.part } : t));
    this.#commit({ themes });
  }

  // Selection

  select(ids: number[]) {
    if (this.text && !(ids.length === 1 && ids[0] === this.text.id)) this.endText();
    this.selected = ids;
    this.#merge = null;
  }

  toggle(id: number) {
    this.select(this.selected.includes(id) ? this.selected.filter((i) => i !== id) : [...this.selected, id]);
  }

  selectAll = () => this.select(this.slide?.objects.map((o) => o.id) ?? []);

  /** Moves through the objects in drawing order, for the keyboard. */
  cycle(step: 1 | -1) {
    const ids = this.slide?.objects.map((o) => o.id) ?? [];
    if (!ids.length) return;
    const at = ids.indexOf(this.selected.at(-1) ?? -1);
    this.select([ids[at < 0 ? (step > 0 ? 0 : ids.length - 1) : (at + step + ids.length) % ids.length]]);
  }

  // Text

  canType = (object: Obj | null): object is Obj => Boolean(object?.text && object.kind === 'shape');

  startText(id: number, all = false) {
    const object = this.slide?.objects.find((o) => o.id === id) ?? null;
    if (this.text?.id === id || !this.canType(object)) return;
    this.endText();
    this.selected = [id];
    const merge = `text-${id}-${++this.#keys}`;
    this.text = new TextSession(object, this.deck.styles[object.style] ?? [], this.look().theme, {
      onchange: (paragraphs) =>
        this.update((o) => (o.text ? { ...o, text: { ...o.text, paragraphs } } : o), merge, [id]),
      onselect: () => this.version++,
      onleave: () => this.endText(),
    });
    if (all) this.text.selectAll();
    this.version++;
  }

  endText() {
    const session = this.text;
    if (!session) return;
    this.text = null;
    this.linkOpen = false;
    session.unmount();
    this.#merge = null;
    // A text box nobody wrote in leaves nothing behind.
    const object = this.slide?.objects.find((o) => o.id === session.id);
    if (object && !object.placeholder && !object.fill && !object.line && !hasText(object.text)) {
      const last = this.#undo.at(-1);
      const slide = last?.slides.find((s) => s.key === this.current);
      if (last && slide && !slide.objects.some((o) => o.id === object.id)) {
        // It was only just made, so undoing should not bring it back.
        this.slides = last.slides;
        this.#undo = this.#undo.slice(0, -1);
        this.selected = [];
      } else this.remove([object.id]);
    }
  }

  #texts(change: (body: TextBody) => TextBody, merge: string | null = null) {
    this.update((o) => (o.text && o.kind === 'shape' ? { ...o, text: change(o.text) } : o), merge);
  }

  setRuns(change: RunChange) {
    if (this.text) this.text.runs(change);
    else this.#texts((body) => changeRuns(body, change));
  }

  setParagraphs(change: (p: Omit<Paragraph, 'runs'>) => ParaChange) {
    if (this.text) this.text.paragraphs(change);
    else this.#texts((body) => changeParagraphs(body, change));
  }

  flip = (key: 'bold' | 'italic' | 'underline' | 'strike') => this.setRuns({ [key]: !this.format[key] });
  setShift = (shift: number) => this.setRuns({ shift: this.format.shift === shift ? null : shift });
  setAlign = (align: Align) => this.setParagraphs(() => ({ align }));

  setSize(value: number) {
    const size = Math.round(Math.min(800, Math.max(1, value)) * 10) / 10;
    if (Number.isFinite(size)) this.setRuns({ size });
  }

  stepSize(direction: 1 | -1) {
    const sizes = [8, 10, 12, 14, 16, 18, 20, 24, 28, 32, 36, 40, 48, 54, 60, 72, 88, 96];
    const now = this.format.size;
    const next = direction > 0 ? sizes.find((s) => s > now) : sizes.findLast((s) => s < now);
    this.setSize(next ?? now + direction * 8);
  }

  toggleList(kind: 'bullet' | 'number') {
    const off = this.format.list === kind;
    const object = this.objects.find((o) => o.text);
    const style = this.deck.styles[object?.style ?? this.deck.textStyle];
    this.setParagraphs((p) => {
      const base = levelOf(style, p.level).para;
      if (off) {
        const inherited = base.bullet && base.bullet.kind !== 'none';
        return {
          bullet: inherited ? { kind: 'none' } : null,
          bulletFont: null,
          margin: inherited ? 0 : null,
          indent: inherited ? 0 : null,
        };
      }
      // The style's own bullets need nothing but the removal of what hides them.
      if (kind === 'bullet' && base.bullet?.kind === 'char')
        return { bullet: null, bulletFont: null, margin: null, indent: null };
      const bullet: Bullet =
        kind === 'bullet' ? { kind: 'char', text: '•' } : { kind: 'number', style: 'arabicPeriod', start: 1 };
      const hanging = (base.indent ?? 0) < 0;
      return {
        bullet,
        bulletFont: kind === 'bullet' ? 'Arial' : null,
        margin: hanging ? null : 22 + p.level * 28,
        indent: hanging ? null : -22,
      };
    });
  }

  changeLevel = (step: number) =>
    this.setParagraphs((p) => ({ level: Math.min(8, Math.max(0, p.level + step)) }));
  setBody = (change: Partial<TextBody>) => this.#texts((body) => ({ ...body, ...change }));

  clearFormatting() {
    const none = Object.fromEntries(RUN_KEYS.map((k) => [k, null])) as RunChange;
    this.setRuns(none);
  }

  // Objects

  #nextId = () => Math.max(1, ...(this.slide?.objects.map((o) => o.id) ?? [])) + 1;

  add(objects: Obj[], merge: string | null = null) {
    if (!objects.length) return;
    if (!this.slide) this.addSlide();
    this.updateSlide((s) => ({ ...s, objects: [...s.objects, ...objects] }), merge);
    this.selected = objects.map((o) => o.id);
  }

  /** Draws the chosen tool into a box. */
  insert(tool: string, place: Box & { flipH?: boolean; flipV?: boolean }) {
    this.endText();
    this.tool = null;
    if (!this.slide) this.addSlide();
    const id = this.#nextId();
    const base = {
      id,
      kind: 'shape' as const,
      rotation: 0,
      flipH: false,
      flipV: false,
      style: this.deck.textStyle,
    };
    if (tool === 'line' || tool === 'arrow' || tool === 'doubleArrow') {
      const line = { ...LINE, tail: tool !== 'line', head: tool === 'doubleArrow' };
      this.add([{ ...base, ...place, name: `Line ${id}`, shape: 'line', line }]);
      return;
    }
    if (tool === 'text') {
      const text: TextBody = { ...EMPTY_TEXT, fit: 'grow' };
      const h = levelOf(this.deck.styles[this.deck.textStyle], 0).run.size ?? 18;
      this.add([
        { ...base, ...place, h: Math.ceil(h * 1.35 + 7.2), name: `Text ${id}`, shape: 'rect', text },
      ]);
      this.startText(id);
      return;
    }
    const middle = { level: 0, align: 'center' as const, runs: [] as Run[], end: { text: '', color: 'lt1' } };
    this.add([
      {
        ...base,
        ...place,
        name: `Shape ${id}`,
        shape: tool,
        fill: { kind: 'solid', color: 'accent1' },
        text: { ...EMPTY_TEXT, anchor: 'middle', paragraphs: [middle] },
      },
    ]);
  }

  /** For the keyboard: puts the chosen tool in the middle of the slide. */
  insertInMiddle(tool: string) {
    const flat = tool === 'line' || tool === 'arrow' || tool === 'doubleArrow';
    const [w, h] = flat ? [200, 0] : tool === 'text' ? [320, 30] : [160, 110];
    this.insert(tool, { x: (this.deck.width - w) / 2, y: (this.deck.height - h) / 2, w, h });
  }

  async insertImage() {
    try {
      const image = await ipc.pickImage(this.doc);
      if (image) this.placeImage(image);
    } catch (error) {
      app.fail(error);
    }
  }

  placeImage(image: ImageRef) {
    this.endText();
    const { width, height } = this.deck;
    // An empty box that is selected says where the picture should go.
    const holder = this.object?.placeholder && !hasText(this.object.text) ? this.object : null;
    const room = holder ?? { x: width * 0.1, y: height * 0.1, w: width * 0.8, h: height * 0.8 };
    const natural = [image.width * 0.75, image.height * 0.75];
    const scale = Math.min(room.w / natural[0], room.h / natural[1], holder ? Infinity : 1);
    const [w, h] = natural.map((v) => Math.round(v * scale * 100) / 100);
    const id = holder?.id ?? this.#nextId();
    const object: Obj = {
      id,
      kind: 'image',
      name: `Picture ${id}`,
      x: Math.round((room.x + (room.w - w) / 2) * 100) / 100,
      y: Math.round((room.y + (room.h - h) / 2) * 100) / 100,
      w,
      h,
      rotation: 0,
      flipH: false,
      flipV: false,
      shape: 'rect',
      style: this.deck.textStyle,
      media: image.media,
    };
    if (holder) this.update(() => object, null, [id]);
    else this.add([object]);
  }

  remove(ids = this.selected, merge: string | null = null) {
    if (this.text) this.endText();
    this.updateSlide((s) => {
      const objects = s.objects.filter((o) => !ids.includes(o.id));
      return objects.length === s.objects.length ? s : { ...s, objects };
    }, merge);
    this.selected = this.selected.filter((id) => !ids.includes(id));
  }

  /** Copies within a presentation keep their original. Placeholders become ordinary boxes. */
  #copies(objects: Obj[], shift: number): Obj[] {
    let id = this.#nextId();
    return objects.map((o) => {
      const loose = o.placeholder && o.kind !== 'opaque' ? detach(o, { ...this.view, slides: [] }) : o;
      return { ...loose, id: id++, x: o.x + shift, y: o.y + shift };
    });
  }

  duplicate() {
    this.endText();
    this.add(this.#copies(this.objects, 12));
  }

  move = (dx: number, dy: number, merge: string | null = null) =>
    this.update((o) => ({ ...o, x: round(o.x + dx), y: round(o.y + dy) }), merge);

  order(to: 'front' | 'back' | 'forward' | 'backward') {
    this.updateSlide((s) => {
      const chosen = (o: Obj) => this.selected.includes(o.id);
      const objects = [...s.objects];
      if (to === 'front') objects.sort((a, b) => Number(chosen(a)) - Number(chosen(b)));
      if (to === 'back') objects.sort((a, b) => Number(chosen(b)) - Number(chosen(a)));
      const swap = (i: number, j: number) => {
        if (chosen(objects[i]) && objects[j] && !chosen(objects[j]))
          [objects[i], objects[j]] = [objects[j], objects[i]];
      };
      if (to === 'forward') for (let i = objects.length - 2; i >= 0; i--) swap(i, i + 1);
      if (to === 'backward') for (let i = 1; i < objects.length; i++) swap(i, i - 1);
      return { ...s, objects };
    });
  }

  /** One object is lined up with the slide, several with each other. */
  align(to: 'left' | 'center' | 'right' | 'top' | 'middle' | 'bottom') {
    const area =
      this.objects.length > 1
        ? union(this.objects.map(bounds))
        : { x: 0, y: 0, w: this.deck.width, h: this.deck.height };
    this.update((o) => {
      const b = bounds(o);
      const x = { left: area.x, center: area.x + (area.w - b.w) / 2, right: area.x + area.w - b.w };
      const y = { top: area.y, middle: area.y + (area.h - b.h) / 2, bottom: area.y + area.h - b.h };
      if (to in x) return { ...o, x: round(o.x + x[to as keyof typeof x] - b.x) };
      return { ...o, y: round(o.y + y[to as keyof typeof y] - b.y) };
    });
  }

  /** Makes the gaps between three or more objects equal. */
  distribute(axis: 'x' | 'y') {
    const size = axis === 'x' ? 'w' : 'h';
    const boxes = this.objects
      .map((o) => ({ id: o.id, box: bounds(o) }))
      .sort((a, b) => a.box[axis] - b.box[axis]);
    if (boxes.length < 3) return;
    const all = union(boxes.map((b) => b.box));
    const gap = (all[size] - boxes.reduce((sum, b) => sum + b.box[size], 0)) / (boxes.length - 1);
    const shift: Record<number, number> = {};
    let at = all[axis];
    for (const { id, box } of boxes) {
      shift[id] = at - box[axis];
      at += box[size] + gap;
    }
    this.update((o) => ({ ...o, [axis]: round(o[axis] + shift[o.id]) }));
  }

  setFill = (fill: Fill | undefined) =>
    this.update((o) => (o.kind === 'shape' && o.shape !== 'line' ? { ...o, fill } : o));
  setLine = (change: Partial<Line> | null) =>
    this.update((o) => {
      if (o.kind === 'opaque') return o;
      const next = { ...o, line: change ? { ...LINE, ...o.line, ...change } : undefined };
      return next;
    });

  // Clipboard

  copy(data: DataTransfer | null): boolean {
    const { objects } = this;
    if (!objects.length || !data || !this.slide) return false;
    const deck = { ...this.view, slides: [] };
    clip = {
      key: crypto.randomUUID(),
      doc: this.doc,
      slide: this.current,
      text: objects
        .map((o) => plainText(o.text))
        .filter(Boolean)
        .join('\n\n'),
      objects,
      loose: objects.filter((o) => o.kind !== 'opaque').map((o) => detach(o, deck, true)),
    };
    data.setData('text/plain', clip.text);
    data.setData('text/html', `<div data-nex-slides="${clip.key}"></div>`);
    return true;
  }

  async paste(data: { html: string; text: string; image: Blob | null }) {
    try {
      const own = clip && data.html.includes(`data-nex-slides="${clip.key}"`) ? clip : null;
      if (own?.doc === this.doc) {
        // Pasting beside the original would hide one of them.
        this.add(this.#copies(own.objects, own.slide === this.current ? 12 : 0));
      } else if (own) {
        await this.#pasteForeign(own);
      } else if (data.image) {
        this.placeImage(await ipc.addImage(this.doc, await data.image.arrayBuffer()));
      } else if (data.text.trim()) {
        this.insertInMiddle('text');
        this.text?.insert(data.text);
        this.endText();
      }
    } catch (error) {
      app.fail(error);
    }
  }

  async #pasteForeign(from: Clip) {
    // eslint-disable-next-line svelte/prefer-svelte-reactivity -- a local lookup, never shown
    const media = new Map<string, string>();
    for (const o of from.loose) {
      const used = [o.media, o.fill?.kind === 'image' ? o.fill.media : undefined];
      for (const id of used) {
        if (id && !media.has(id)) media.set(id, (await ipc.copyImage(from.doc, id, this.doc)).media);
      }
    }
    const objects = from.loose.map((o): Obj => {
      const fill = o.fill?.kind === 'image' ? { ...o.fill, media: media.get(o.fill.media)! } : o.fill;
      return { ...o, fill, media: o.media && media.get(o.media), style: this.deck.textStyle };
    });
    this.add(this.#copies(objects, 0));
    if (from.loose.length < from.objects.length) {
      feedback.toast('Tables, charts and groups can only be copied within the same presentation.', 'warning');
    }
  }

  /** For the buttons, which have no clipboard event. */
  async pasteFromSystem() {
    try {
      const text = await navigator.clipboard.readText().catch(() => '');
      const html = clip && text.replace(/\r\n/g, '\n') === clip.text ? `data-nex-slides="${clip.key}"` : '';
      let image: Blob | null = null;
      if (!html && !text) {
        for (const item of await navigator.clipboard.read()) {
          const type = item.types.find((t) => t.startsWith('image/'));
          if (type) image = await item.getType(type);
        }
      }
      if (this.text && text) this.text.insert(text);
      else await this.paste({ html, text, image });
    } catch (error) {
      app.fail(error);
    }
  }

  // Slide show

  show(fromStart: boolean) {
    this.endText();
    const first = this.slides.findIndex((s, i) => !s.hidden && (fromStart || i >= this.index));
    if (first < 0) feedback.toast('There are no slides to show.', 'warning');
    else this.showing = first;
  }

  // Editor interface

  content(): Deck {
    return { ...this.deck, themes: this.themes, slides: this.slides };
  }

  async preparePrint(root: HTMLElement): Promise<PageSize> {
    this.endText();
    this.#endPrint();
    const shown = this.slides.filter((s) => !s.hidden);
    if (!shown.length) throw { code: 'invalid', message: 'There are no slides to print.' };
    // Pictures used as fills are not elements, so they are loaded here.
    // eslint-disable-next-line svelte/prefer-svelte-reactivity -- a local list, never shown
    const media = new Set<string>();
    const visit = (o: Obj) => {
      if (o.media) media.add(o.media);
      if (o.fill?.kind === 'image') media.add(o.fill.media);
      o.children?.forEach(visit);
    };
    for (const slide of shown) {
      const layout = this.deck.layouts[slide.layout];
      const fill = slide.background ?? layout.background;
      if (fill.kind === 'image') media.add(fill.media);
      [...slide.objects, ...layout.fixed].forEach(visit);
    }
    await Promise.all(
      [...media].map((id) => {
        const image = new Image();
        image.src = mediaUrl(this.doc, id);
        return image.decode().catch(() => undefined);
      }),
    );
    this.#print = mount(PrintView, {
      target: root,
      props: { deck: this.view, slides: shown, all: this.slides, doc: this.doc },
    });
    flushSync();
    const mm = 25.4 / 72;
    return { width: this.deck.width * mm, height: this.deck.height * mm };
  }

  #endPrint() {
    if (this.#print) void unmount(this.#print);
    this.#print = null;
  }

  dispose() {
    this.endText();
    this.#endPrint();
  }

  commands(): Command[] {
    const group = 'Slides';
    const some = () => this.selected.length > 0;
    return [
      { id: 's-new', title: 'New slide', group, shortcut: 'Ctrl+M', run: () => this.addSlide() },
      { id: 's-copy', title: 'Duplicate slide', group, run: () => this.duplicateSlide() },
      { id: 's-delete', title: 'Delete slide', group, run: () => this.deleteSlide() },
      { id: 's-show', title: 'Slide show from start', group, shortcut: 'F5', run: () => this.show(true) },
      {
        id: 's-here',
        title: 'Slide show from this slide',
        group,
        shortcut: 'Shift+F5',
        run: () => this.show(false),
      },
      { id: 's-text', title: 'Insert text box', group, run: () => this.insertInMiddle('text') },
      { id: 's-image', title: 'Insert image', group, run: () => void this.insertImage() },
      { id: 's-hide', title: 'Hide or show slide', group, run: this.toggleHidden },
      { id: 's-front', title: 'Bring to front', group, enabled: some, run: () => this.order('front') },
      { id: 's-back', title: 'Send to back', group, enabled: some, run: () => this.order('back') },
    ];
  }
}

const round = (v: number) => Math.round(v * 100) / 100;

export async function create(tab: Tab, opened: Opened, template?: string): Promise<SlidesEditor> {
  const deck = opened.content as Deck;
  if (template) {
    const { applyTemplate } = await import('./templates');
    applyTemplate(deck, template);
  }
  const editor = new SlidesEditor(tab, deck);
  if (!opened.path && !opened.dirty && !deck.slides.length) editor.start();
  return editor;
}
