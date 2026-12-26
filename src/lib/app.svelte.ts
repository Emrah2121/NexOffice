import type { Component } from 'svelte';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { feedback } from './feedback.svelte';
import { baseName } from './format';
import { asError, ipc } from './ipc';
import { settings } from './settings.svelte';
import type { Command } from './shortcuts';
import type { Format, Kind, Opened, PageSize, RecentFile, RecoveryRecord } from './types';

export type HomeView =
  'home' | 'recent' | 'document' | 'spreadsheet' | 'presentation' | 'pdf' | 'templates' | 'settings';

/** What each document type provides to the shell. */
export interface Editor {
  /** Data for saving; workbooks live in Rust and return null. */
  content(): unknown;
  /** Finishes edits that are still under way. False means that one was refused. */
  finish?(): Promise<boolean>;
  commands(): Command[];
  /** Fills the print root and returns the page size. */
  preparePrint?(root: HTMLElement): Promise<PageSize>;
  /** Asks for print options first. False means that the user cancelled. */
  askPrint?(): Promise<boolean>;
  /** Called when the print root has been emptied. */
  printed?(): void;
  /** Called when the document closes. */
  dispose?(): void;
}

export interface EditorModule {
  create(tab: Tab, opened: Opened, template?: string): Editor | Promise<Editor>;
  View: Component<{ tab: Tab }>;
}

const EDITORS: Partial<Record<Kind, () => Promise<EditorModule>>> = {};

export function registerEditor(kind: Kind, load: () => Promise<EditorModule>) {
  EDITORS[kind] = load;
}

export const canEdit = (kind: Kind) => kind in EDITORS;

const NEW_NAMES: Record<Kind, string> = {
  document: 'Document',
  spreadsheet: 'Workbook',
  presentation: 'Presentation',
  pdf: 'PDF',
};
const NEW_FORMAT: Record<Kind, Format> = {
  document: 'docx',
  spreadsheet: 'xlsx',
  presentation: 'pptx',
  pdf: 'pdf',
};

export class Tab {
  readonly id: string;
  readonly kind: Kind;
  name = $state('');
  path = $state<string | null>(null);
  format = $state<Format>('docx');
  dirty = $state(false);
  saving = $state(false);
  readOnly = $state(false);
  warnings = $state<string[]>([]);
  editor!: Editor;
  View!: Component<{ tab: Tab }>;
  /** Changes since the last recovery copy. */
  needsSnapshot = false;
  /** Counts edits, so a save can tell whether more happened while it ran. */
  revision = 0;

  constructor(opened: Opened) {
    this.id = opened.id;
    this.kind = opened.kind;
    this.name = opened.name;
    this.path = opened.path;
    this.format = opened.format;
    this.dirty = opened.dirty;
    this.readOnly = opened.readOnly;
    this.warnings = opened.warnings;
  }

  touch() {
    this.revision++;
    this.dirty = true;
    this.needsSnapshot = true;
  }
}

class App {
  version = $state('');
  recent = $state<RecentFile[]>([]);
  recovery = $state<RecoveryRecord[]>([]);
  tabs = $state<Tab[]>([]);
  activeId = $state<string | null>(null);
  homeView = $state<HomeView>('home');
  searchOpen = $state(false);
  busy = $state<string | null>(null);
  ready = $state(false);
  #counters: Partial<Record<Kind, number>> = {};
  #snapshotTimer: ReturnType<typeof setInterval> | undefined;

  get active(): Tab | null {
    return this.tabs.find((t) => t.id === this.activeId) ?? null;
  }

  async start() {
    try {
      const boot = await ipc.boot();
      this.version = boot.version;
      this.recent = boot.recent;
      this.recovery = boot.recovery;
      settings.load(boot.settings);
      this.ready = true;
      this.scheduleSnapshots();
      await getCurrentWindow().show();
      for (const file of boot.files) await this.open(file);
    } catch (error) {
      this.ready = true;
      settings.applyTheme();
      await getCurrentWindow().show();
      this.fail(error);
    }
  }

  fail(error: unknown) {
    feedback.toast(asError(error).message, 'error');
  }

  showHome(view: HomeView = this.homeView) {
    this.homeView = view;
    this.activeId = null;
  }

  activate(id: string) {
    this.activeId = id;
  }

  cycle(step: number) {
    if (!this.tabs.length) return;
    // Home counts as the first stop.
    const at = this.tabs.findIndex((t) => t.id === this.activeId) + 1;
    const next = (at + step + this.tabs.length + 1) % (this.tabs.length + 1);
    this.activeId = next === 0 ? null : this.tabs[next - 1].id;
  }

  async #attach(opened: Opened, template?: string): Promise<Tab> {
    const load = EDITORS[opened.kind];
    if (!load) {
      await ipc.close(opened.id);
      throw { code: 'unsupported_type', message: `${NEW_NAMES[opened.kind]} files cannot be opened yet.` };
    }
    const tab = new Tab(opened);
    try {
      const module = await load();
      tab.editor = await module.create(tab, opened, template);
      tab.View = module.View;
    } catch (error) {
      await ipc.close(opened.id);
      throw error;
    }
    this.tabs.push(tab);
    this.activeId = tab.id;
    return tab;
  }

  async #working<T>(label: string, work: () => Promise<T>): Promise<T | undefined> {
    this.busy = label;
    try {
      return await work();
    } catch (error) {
      this.fail(error);
    } finally {
      this.busy = null;
    }
  }

  async open(path: string) {
    const same = this.tabs.find((t) => t.path?.toLowerCase() === path.toLowerCase());
    if (same) {
      this.activate(same.id);
      return;
    }
    await this.#working('Opening…', async () => {
      const tab = await this.#attach(await ipc.open(path));
      for (const warning of tab.warnings) feedback.toast(warning, 'warning');
      await this.refreshRecent();
    });
  }

  async openDialog(kind?: Kind) {
    try {
      for (const path of await ipc.pickOpen(kind)) await this.open(path);
    } catch (error) {
      this.fail(error);
    }
  }

  async create(kind: Kind, template?: string) {
    await this.#working('Creating…', async () => {
      const number = (this.#counters[kind] = (this.#counters[kind] ?? 0) + 1);
      await this.#attach(await ipc.create(kind, `${NEW_NAMES[kind]} ${number}`), template);
    });
  }

  /** Returns false if the user cancelled or saving failed. */
  async save(tab: Tab): Promise<boolean> {
    if (tab.kind === 'pdf') return true;
    if (!tab.path || tab.readOnly) return this.saveAs(tab);
    return this.#write(tab, tab.path);
  }

  async saveAs(tab: Tab): Promise<boolean> {
    if (tab.kind === 'pdf') return true;
    try {
      const format = ['docm', 'xlsm', 'pptm'].includes(tab.format) ? tab.format : NEW_FORMAT[tab.kind];
      const path = await ipc.pickSave(format, `${baseName(tab.name)}.${format}`);
      return path ? await this.#write(tab, path) : false;
    } catch (error) {
      this.fail(error);
      return false;
    }
  }

  async #write(tab: Tab, path: string, overwrite = false): Promise<boolean> {
    if (tab.saving) return false;
    tab.saving = true;
    try {
      if (tab.editor.finish && !(await tab.editor.finish())) return false;
      const revision = tab.revision;
      const saved = await ipc.save(tab.id, path, tab.editor.content(), overwrite);
      tab.path = saved.path;
      tab.name = saved.name;
      tab.format = saved.format;
      tab.readOnly = false;
      if (tab.revision === revision) {
        tab.dirty = false;
        tab.needsSnapshot = false;
      }
      for (const warning of saved.warnings) feedback.toast(warning, 'warning');
      if (!saved.warnings.length) feedback.toast(`Saved ${saved.name}`, 'success');
      await this.refreshRecent();
      return true;
    } catch (error) {
      if (asError(error).code !== 'changed_on_disk') {
        this.fail(error);
        return false;
      }
    } finally {
      tab.saving = false;
    }
    const choice = await feedback.ask(
      'File changed outside NexOffice',
      `Another program changed “${tab.name}” after you opened it. Overwriting replaces those changes.`,
      [
        { id: 'copy', label: 'Save a copy', tone: 'primary' },
        { id: 'overwrite', label: 'Overwrite', tone: 'danger' },
      ],
    );
    if (choice === 'overwrite') return this.#write(tab, path, true);
    return choice === 'copy' ? this.saveAs(tab) : false;
  }

  /** Returns false if the user cancelled. */
  async close(tab: Tab): Promise<boolean> {
    // Already closed, or it never opened completely.
    if (!this.tabs.includes(tab)) return true;
    const finished = (await tab.editor.finish?.()) ?? true;
    if (tab.dirty || !finished) {
      this.activate(tab.id);
      const choice = await feedback.ask('Save changes?', `“${tab.name}” has changes that are not saved.`, [
        { id: 'save', label: 'Save', tone: 'primary' },
        { id: 'discard', label: "Don't save", tone: 'danger' },
      ]);
      if (choice === null) return false;
      if (choice === 'save' && !(await this.save(tab))) return false;
    }
    const at = this.tabs.indexOf(tab);
    if (at < 0) return true;
    this.tabs.splice(at, 1);
    if (this.activeId === tab.id) {
      this.activeId = (this.tabs[at] ?? this.tabs[at - 1])?.id ?? null;
    }
    tab.editor.dispose?.();
    await ipc.close(tab.id).catch((e) => this.fail(e));
    return true;
  }

  /** Closes every document, then the window. */
  async quit() {
    for (const tab of [...this.tabs]) if (!(await this.close(tab))) return;
    await getCurrentWindow().destroy();
  }

  async refreshRecent() {
    this.recent = await ipc.recentList();
  }

  async pin(file: RecentFile) {
    try {
      await ipc.recentPin(file.path, !file.pinned);
      await this.refreshRecent();
    } catch (error) {
      this.fail(error);
    }
  }

  async forget(file: RecentFile) {
    try {
      await ipc.recentRemove(file.path);
      await this.refreshRecent();
    } catch (error) {
      this.fail(error);
    }
  }

  async recover(record: RecoveryRecord) {
    await this.#working('Recovering…', async () => {
      await this.#attach(await ipc.recoveryOpen(record.key));
      this.recovery = this.recovery.filter((r) => r.key !== record.key);
    });
  }

  async discardRecovery(record: RecoveryRecord) {
    try {
      await ipc.recoveryDiscard(record.key);
      this.recovery = this.recovery.filter((r) => r.key !== record.key);
    } catch (error) {
      this.fail(error);
    }
  }

  scheduleSnapshots() {
    clearInterval(this.#snapshotTimer);
    const seconds = settings.values.recoverySeconds;
    if (seconds > 0) this.#snapshotTimer = setInterval(() => void this.snapshot(), seconds * 1000);
  }

  /** Writes recovery copies of documents that changed. */
  async snapshot() {
    for (const tab of this.tabs) {
      if (!tab.needsSnapshot || tab.saving) continue;
      tab.needsSnapshot = false;
      try {
        await ipc.snapshot(tab.id, tab.name, tab.editor.content());
      } catch (error) {
        tab.needsSnapshot = true;
        console.warn('Recovery copy failed', asError(error).message);
      }
    }
  }

  async #print<T>(tab: Tab, use: (page: PageSize) => Promise<T>): Promise<T | undefined> {
    const root = document.getElementById('print-root');
    if (!root || !tab.editor.preparePrint) return undefined;
    try {
      const page = await tab.editor.preparePrint(root);
      await Promise.all(
        [...root.querySelectorAll<HTMLImageElement>('img:not([data-ready])')].map((image) =>
          image.decode().catch(() => undefined),
        ),
      );
      return await use(page);
    } finally {
      root.replaceChildren();
      tab.editor.printed?.();
    }
  }

  async exportPdf(tab: Tab) {
    if (!tab.editor.preparePrint) return;
    try {
      const path = await ipc.pickSave('pdf', `${baseName(tab.name)}.pdf`);
      if (!path) return;
      await this.#working('Creating PDF…', async () => {
        await this.#print(tab, (page) => ipc.exportPdf(path, page));
        await this.#closeStale(path);
        feedback.toast('PDF created', 'success', { label: 'Open', run: () => void this.open(path) });
      });
    } catch (error) {
      this.fail(error);
    }
  }

  /** An open PDF that was just replaced would show pages of the old file. */
  async #closeStale(path: string) {
    const old = this.tabs.find((t) => t.kind === 'pdf' && t.path?.toLowerCase() === path.toLowerCase());
    if (old) await this.close(old);
  }

  /** Copies a PDF, which is also how a print preview is kept. */
  async saveCopy(tab: Tab) {
    try {
      const path = await ipc.pickSave('pdf', `${baseName(tab.name)}.pdf`);
      if (!path) return;
      await this.#working('Saving…', async () => {
        await ipc.copyPdf(tab.id, path);
        if (tab.path?.toLowerCase() !== path.toLowerCase()) await this.#closeStale(path);
        feedback.toast('Copy saved', 'success', { label: 'Open', run: () => void this.open(path) });
      });
    } catch (error) {
      this.fail(error);
    }
  }

  async openLink(url: string) {
    try {
      await ipc.openLink(url);
    } catch (error) {
      this.fail(error);
    }
  }

  async printPreview(tab: Tab) {
    await this.#working('Preparing preview…', async () => {
      const opened = await this.#print(tab, (page) =>
        ipc.printPreview(page, `Preview of ${baseName(tab.name)}`),
      );
      if (opened) await this.#attach(opened);
    });
  }

  async print(tab: Tab) {
    if (tab.editor.askPrint && !(await tab.editor.askPrint())) return;
    await this.#working('Preparing to print…', () => this.#print(tab, async () => window.print()));
  }
}

export const app = new App();
