import type { PDFDocumentLoadingTask, PDFDocumentProxy, PDFPageProxy, RenderTask } from 'pdfjs-dist';
import { AnnotationMode } from 'pdfjs-dist';
import { app, type Editor, type Tab } from '$lib/app.svelte';
import { feedback } from '$lib/feedback.svelte';
import { asError } from '$lib/ipc';
import type { Command } from '$lib/shortcuts';
import type { PageSize } from '$lib/types';
import { turn } from './pages';
import { ChangedError, openPdf } from './source';
import type { Viewer } from './viewer';

export type Fit = 'page-width' | 'page-fit' | null;
export interface Heading {
  title: string;
  level: number;
  dest: string | unknown[] | null;
  url: string | null;
}
export interface Matches {
  current: number;
  total: number;
  searching: boolean;
}

const MM = 25.4 / 72;
const PRINT_DPI = 200;
const PRINT_PIXELS = 12_000_000;

export class PdfEditor implements Editor {
  readonly tab: Tab;
  doc = $state.raw<PDFDocumentProxy | null>(null);
  /** Set while the file waits for its password. */
  password = $state.raw<{ wrong: boolean; submit: (text: string) => void } | null>(null);
  page = $state(1);
  scale = $state(1);
  fit = $state<Fit>('page-width');
  rotation = $state(0);
  side = $state<'pages' | 'contents' | null>('pages');
  findOpen = $state(false);
  matches = $state.raw<Matches>({ current: 0, total: 0, searching: false });
  headings = $state.raw<Heading[]>([]);
  /** Set while the user chooses which pages to print. */
  asking = $state.raw<((pages: number[] | null) => void) | null>(null);
  /** The viewer on screen; it exists only while the tab is showing. */
  viewer: Viewer | null = null;
  /** Where the reader was, to return there after switching tabs. */
  place: { page: number; left: number; top: number } | null = null;
  readonly count = $derived(this.doc?.numPages ?? 0);

  #task: PDFDocumentLoadingTask | null = null;
  #close: (() => Promise<void>) | null = null;
  #print: number[] = [];
  #urls: string[] = [];
  #failed = false;
  #thumbs: Promise<unknown> = Promise.resolve();

  constructor(tab: Tab) {
    this.tab = tab;
  }

  /** Resolves once the first page can be shown or the password is needed. */
  async open() {
    const { task, close } = await openPdf(this.tab.id, (error) => this.fail(error));
    this.#task = task;
    this.#close = close;
    const asked = new Promise<void>((resolve) => {
      task.onPassword = (submit: (text: string) => void, reason: number) => {
        this.password = { wrong: reason === 2, submit };
        resolve();
      };
    });
    const loaded = task.promise.then(async (doc) => {
      this.doc = doc;
      this.password = null;
      await this.#readHeadings(doc);
    });
    try {
      await Promise.race([loaded, asked]);
    } catch (error) {
      await close();
      throw explain(error);
    }
    // A wrong password asks again, so this only fails for a damaged file.
    if (this.password) loaded.catch((error) => this.#task && this.fail(explain(error)));
  }

  fail(error: unknown) {
    if (this.#failed) return;
    this.#failed = true;
    const path = this.tab.path;
    const action =
      error instanceof ChangedError && path
        ? {
            label: 'Open again',
            run: () => void app.close(this.tab).then(() => app.open(path)),
          }
        : undefined;
    feedback.toast(asError(error).message, 'error', action);
  }

  async #readHeadings(doc: PDFDocumentProxy) {
    type Item = { title: string; dest: Heading['dest']; url: string | null; items: Item[] };
    const list: Heading[] = [];
    const add = (items: Item[], level: number) => {
      for (const { title, dest, url, items: below } of items) {
        if (list.length >= 2000 || level > 12) return;
        list.push({ title: title.trim() || 'Untitled', level, dest, url });
        add(below, level + 1);
      }
    };
    try {
      add(((await doc.getOutline()) as Item[] | null) ?? [], 0);
    } catch {
      // A broken table of contents must not stop the pages from being read.
    }
    this.headings = list;
  }

  go(page: number) {
    if (!this.count || !Number.isFinite(page)) return;
    this.page = Math.min(this.count, Math.max(1, Math.round(page)));
    this.viewer?.go(this.page);
  }
  rotate(by: number) {
    this.rotation = turn(this.rotation, by);
    this.viewer?.rotate(this.rotation);
  }
  setFit(fit: Exclude<Fit, null>) {
    this.fit = fit;
    this.viewer?.zoom(fit);
  }
  setScale(scale: number) {
    this.fit = null;
    this.scale = Math.min(5, Math.max(0.1, scale));
    this.viewer?.zoom(this.scale);
  }
  follow(heading: Heading) {
    if (heading.dest) void this.viewer?.link(heading.dest);
    else if (heading.url) this.openLink(heading.url);
  }
  openLink(url: string) {
    void feedback
      .ask('Open this link?', url, [{ id: 'open', label: 'Open in browser', tone: 'primary' }])
      .then(async (choice) => {
        if (choice === 'open') await app.openLink(url);
      });
  }

  /** Draws a page for the thumbnail list, one at a time so that reading stays smooth. */
  thumb(number: number, canvas: HTMLCanvasElement, width: number, height: number): () => void {
    const { doc, rotation } = this;
    let task: RenderTask | null = null;
    let page: PDFPageProxy | null = null;
    let stopped = false;
    this.#thumbs = this.#thumbs.then(async () => {
      if (stopped || !doc) return;
      try {
        page = await doc.getPage(number);
        if (stopped) return;
        const full = page.getViewport({ scale: 1, rotation: turn(page.rotate, rotation) });
        const fit = Math.min(width / full.width, height / full.height);
        const ratio = Math.min(2, window.devicePixelRatio);
        const viewport = page.getViewport({ scale: fit * ratio, rotation: turn(page.rotate, rotation) });
        canvas.width = Math.max(1, Math.round(viewport.width));
        canvas.height = Math.max(1, Math.round(viewport.height));
        canvas.style.width = `${canvas.width / ratio}px`;
        task = page.render({ canvas, viewport });
        await task.promise;
      } catch (error) {
        if (!stopped && error instanceof ChangedError) this.fail(error);
      } finally {
        // The small picture is enough; the page's own pictures would stay in memory.
        page?.cleanup();
      }
    });
    return () => {
      stopped = true;
      task?.cancel();
      canvas.width = 0;
      canvas.height = 0;
    };
  }

  /** Lets the user choose the pages. Resolves to false if they cancel. */
  async askPrint(): Promise<boolean> {
    if (!this.doc) return false;
    this.asking?.(null);
    const pages = await new Promise<number[] | null>((resolve) => (this.asking = resolve));
    this.asking = null;
    this.#print = pages ?? [];
    return this.#print.length > 0;
  }

  async preparePrint(root: HTMLElement): Promise<PageSize> {
    const { doc } = this;
    if (!doc) throw new Error('The document is not open.');
    const sizes: string[] = [];
    let first: PageSize | undefined;
    const holder = document.createElement('div');
    for (const [i, number] of this.#print.entries()) {
      app.busy = `Preparing page ${i + 1} of ${this.#print.length}…`;
      const page = await doc.getPage(number);
      const rotation = turn(page.rotate, this.rotation);
      const { width, height } = page.getViewport({ scale: 1, rotation });
      const size = `${width}pt ${height}pt`;
      if (!sizes.includes(size)) sizes.push(size);
      first ??= { width: width * MM, height: height * MM };
      const image = await this.#picture(page, rotation, width * height);
      image.style.cssText = `display:block;width:${width}pt;height:${height - 0.1}pt;page:p${sizes.indexOf(size)};break-after:page`;
      holder.append(image);
    }
    (holder.lastElementChild as HTMLElement).style.breakAfter = 'auto';
    const style = document.createElement('style');
    style.textContent = sizes.map((s, i) => `@page p${i}{size:${s};margin:0}`).join('');
    root.replaceChildren(style, ...holder.children);
    return first!;
  }

  async #picture(page: PDFPageProxy, rotation: number, area: number): Promise<HTMLImageElement> {
    const scale = Math.min(PRINT_DPI / 72, Math.sqrt(PRINT_PIXELS / area));
    const viewport = page.getViewport({ scale, rotation });
    const canvas = document.createElement('canvas');
    canvas.width = Math.round(viewport.width);
    canvas.height = Math.round(viewport.height);
    await page.render({
      canvas,
      viewport,
      intent: 'print',
      annotationMode: AnnotationMode.ENABLE,
    }).promise;
    page.cleanup();
    const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve));
    canvas.width = 0;
    if (!blob) throw new Error('There is not enough memory to print this page.');
    const image = new Image();
    const url = URL.createObjectURL(blob);
    this.#urls.push(url);
    await new Promise<void>((resolve, reject) => {
      image.onload = () => resolve();
      image.onerror = () => reject(new Error('A page could not be prepared.'));
      image.src = url;
    });
    // Many large pages must not be unpacked at the same time.
    image.dataset.ready = '';
    return image;
  }

  printed() {
    for (const url of this.#urls) URL.revokeObjectURL(url);
    this.#urls = [];
  }

  content() {
    return null;
  }

  commands(): Command[] {
    const ready = () => this.doc !== null;
    const make = (id: string, title: string, shortcut: string | undefined, run: () => void): Command => ({
      id: `pdf-${id}`,
      title,
      group: 'PDF',
      ...(shortcut && { shortcut }),
      enabled: ready,
      run,
    });
    return [
      make('find', 'Find', 'Ctrl+F', () => (this.findOpen = true)),
      make('copy', 'Save a copy', 'Ctrl+Shift+S', () => void app.saveCopy(this.tab)),
      make('fit-page', 'Fit page', 'Ctrl+0', () => this.setFit('page-fit')),
      make('actual', 'Actual size', 'Ctrl+1', () => this.setScale(1)),
      make('fit-width', 'Fit width', 'Ctrl+2', () => this.setFit('page-width')),
      make('right', 'Rotate right', undefined, () => this.rotate(90)),
      make('left', 'Rotate left', undefined, () => this.rotate(-90)),
      make('next', 'Next page', undefined, () => this.go(this.page + 1)),
      make('previous', 'Previous page', undefined, () => this.go(this.page - 1)),
    ];
  }

  dispose() {
    this.asking?.(null);
    this.printed();
    this.#task = null;
    this.#failed = true;
    void this.#close?.().catch(() => undefined);
  }
}

function explain(error: unknown) {
  const name = error instanceof Error ? error.name : '';
  if (name === 'InvalidPDFException' || name === 'FormatError')
    return { code: 'corrupt', message: 'This PDF is damaged and cannot be opened.' };
  return error;
}

export async function create(tab: Tab) {
  const editor = new PdfEditor(tab);
  await editor.open();
  return editor;
}
