import { AnnotationEditorType, AnnotationMode, type PDFDocumentProxy } from 'pdfjs-dist';
// The viewer takes pdf.js from a global that the import above has set.
import {
  EventBus,
  FindState,
  PDFFindController,
  PDFLinkService,
  PDFViewer,
} from 'pdfjs-dist/web/pdf_viewer.mjs';
import type { Fit, PdfEditor } from './editor.svelte';
import { ASSETS } from './source';

export interface Query {
  text: string;
  matchCase: boolean;
  wholeWord: boolean;
}

/** The pages on screen. pdf.js draws only the visible ones and their neighbours. */
export class Viewer {
  #bus = new EventBus();
  #links = new PDFLinkService({ eventBus: this.#bus });
  #find = new PDFFindController({ linkService: this.#links, eventBus: this.#bus });
  #view: PDFViewer;
  #watch: ResizeObserver;
  #stop = new AbortController();
  #drawn = new Set<number>();
  #rest = 1;

  constructor(
    editor: PdfEditor,
    doc: PDFDocumentProxy,
    private readonly container: HTMLDivElement,
  ) {
    const bus = this.#bus;
    // The types leave out `abortSignal`, which removes the viewer's listeners.
    const options = {
      container,
      eventBus: bus,
      linkService: this.#links,
      findController: this.#find,
      annotationMode: AnnotationMode.ENABLE,
      annotationEditorMode: AnnotationEditorType.DISABLE,
      imageResourcesPath: `${ASSETS}images/`,
      maxCanvasPixels: 16_000_000,
      removePageBorders: true,
      abortSignal: this.#stop.signal,
    };
    this.#view = new PDFViewer(options);
    this.#links.setViewer(this.#view);
    bus.on('pagesinit', () => {
      const { place, rotation, fit, scale } = editor;
      this.#view.currentScaleValue = fit ?? String(scale);
      this.#view.pagesRotation = rotation;
      if (!place) return;
      const destArray = [null, { name: 'XYZ' }, place.left, place.top, null];
      this.#view.scrollPageIntoView({ pageNumber: place.page, destArray });
    });
    bus.on('pagechanging', (e: { pageNumber: number }) => (editor.page = e.pageNumber));
    // Counted from the start, so that a page left half drawn by fast scrolling is freed as well.
    bus.on('pagerender', (e: { pageNumber: number }) => this.#drawn.add(e.pageNumber));
    bus.on('pagerendered', () => this.#release());
    bus.on('scalechanging', (e: { scale: number; presetValue?: string }) => {
      editor.scale = e.scale;
      editor.fit = e.presetValue === 'page-width' || e.presetValue === 'page-fit' ? e.presetValue : null;
    });
    bus.on('updateviewarea', (e: { location?: { pageNumber: number; left: number; top: number } }) => {
      if (e.location) {
        const { pageNumber, left, top } = e.location;
        editor.place = { page: pageNumber, left, top };
      }
      this.#release();
    });
    bus.on('updatefindmatchescount', (e: { matchesCount: { current: number; total: number } }) => {
      editor.matches = { ...e.matchesCount, searching: editor.matches.searching };
    });
    bus.on(
      'updatefindcontrolstate',
      (e: { state: number; matchesCount: { current: number; total: number } }) => {
        editor.matches = { ...e.matchesCount, searching: e.state === FindState.PENDING };
      },
    );
    // Fitting the pages can change the size again, so it waits for the next frame.
    let frame = 0;
    this.#watch = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        if (this.#stop.signal.aborted) return;
        if (editor.fit) this.#view.currentScaleValue = editor.fit;
        this.#view.update();
      });
    });
    this.#watch.observe(container);
    this.#view.setDocument(doc);
    this.#links.setDocument(doc, null);
  }

  /**
   * Frees pages that are far from view. pdf.js alone would keep ten, each as large as the screen.
   * It draws the page after the visible ones in advance, and would draw it again without end if that
   * one were freed, so the neighbours of visible pages always stay.
   */
  #release() {
    const { scrollTop, clientHeight } = this.container;
    const within = (number: number, margin: number) => {
      const div = this.#view.getPageView(number - 1)?.div as HTMLElement | undefined;
      if (!div) return false;
      const { offsetTop, offsetHeight } = div;
      return offsetTop + offsetHeight > scrollTop - margin && offsetTop < scrollTop + clientHeight + margin;
    };
    for (const number of this.#drawn) {
      // The few pixels cover rounding: a page that pdf.js counts as visible must count here too.
      if (within(number, 0.75 * clientHeight) || within(number - 1, 10) || within(number + 1, 10)) continue;
      this.#drawn.delete(number);
      this.#view.getPageView(number - 1).destroy();
    }
  }

  go(page: number) {
    this.#view.currentPageNumber = page;
  }
  zoom(value: number | NonNullable<Fit>) {
    this.#view.currentScaleValue = String(value);
  }
  zoomBy(factor: number) {
    // pdf.js knows whole percents only. What it leaves out is added to the next step.
    const wanted = this.#view.currentScale * this.#rest * factor;
    this.#view.updateScale({
      scaleFactor: wanted / this.#view.currentScale,
      drawingDelay: 200,
    });
    this.#rest = Math.min(1.05, Math.max(0.95, wanted / this.#view.currentScale));
  }
  rotate(angle: number) {
    this.#view.pagesRotation = angle;
  }
  link(dest: string | unknown[]) {
    return this.#links.goToDestination(dest);
  }
  /** `again` moves on from the match that is showing. */
  search(query: Query, again = false, back = false) {
    this.#bus.dispatch('find', {
      source: this,
      type: again ? 'again' : '',
      query: query.text,
      caseSensitive: query.matchCase,
      entireWord: query.wholeWord,
      highlightAll: true,
      findPrevious: back,
      matchDiacritics: false,
    });
  }
  endSearch() {
    this.#bus.dispatch('findbarclose', { source: this });
  }
  selectAll() {
    document.getSelection()?.selectAllChildren(this.container);
  }
  /** Whether Ctrl+A was used and nothing else has been selected since. */
  get allSelected() {
    const selection = document.getSelection();
    return selection?.anchorNode === this.container && selection.focusNode === this.container;
  }
  /** The text of every page, also of those that are not drawn. */
  allText(): Promise<string | null> {
    // The types wrongly allow nothing but null here.
    return this.#view.getAllText(this.#stop.signal as unknown as null);
  }
  close() {
    this.#watch.disconnect();
    this.#stop.abort();
    this.#view.setDocument(null as unknown as PDFDocumentProxy);
    this.#links.setDocument(null, null);
    this.#view.cleanup();
  }
}
