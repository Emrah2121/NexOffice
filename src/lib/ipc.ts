import { invoke } from '@tauri-apps/api/core';
import type {
  Area,
  BookInfo,
  CellWindow,
  Change,
  Chart,
  Detail,
  Edit,
  SeriesData,
  Stats,
} from './sheets/types';
import type {
  AppError,
  Boot,
  FileInfo,
  Format,
  ImageRef,
  Kind,
  Opened,
  PageSize,
  RecentFile,
  Saved,
} from './types';

/** Every call to the Rust core goes through this object. */
export const ipc = {
  /** The offset, in seconds, lets workbooks calculate the local date. */
  boot: () => invoke<Boot>('boot', { utcOffset: new Date().getTimezoneOffset() * -60 }),
  setSetting: (key: string, value: unknown) => invoke<void>('set_setting', { key, value }),
  recentList: () => invoke<RecentFile[]>('recent_list'),
  recentPin: (path: string, pinned: boolean) => invoke<void>('recent_pin', { path, pinned }),
  recentRemove: (path: string) => invoke<void>('recent_remove', { path }),
  recentClear: () => invoke<void>('recent_clear'),
  openLink: (url: string) => invoke<void>('open_link', { url }),
  showLicences: () => invoke<void>('show_licences'),
  revealFile: (path: string) => invoke<void>('reveal_file', { path }),

  pickOpen: (kind?: Kind) => invoke<string[]>('pick_open', { kind: kind ?? null }),
  pickSave: (format: Format, suggested: string) => invoke<string | null>('pick_save', { format, suggested }),
  open: (path: string) => invoke<Opened>('doc_open', { path }),
  create: (kind: Kind, name: string) => invoke<Opened>('doc_new', { kind, name }),
  save: (id: string, path: string, content: unknown, overwriteChanges = false) =>
    invoke<Saved>('doc_save', { id, path, content, overwriteChanges }),
  close: (id: string) => invoke<void>('doc_close', { id }),
  snapshot: (id: string, title: string, content: unknown) =>
    invoke<void>('doc_snapshot', { id, title, content }),
  fileInfo: (path: string) => invoke<FileInfo>('file_info', { path }),
  recoveryOpen: (key: string) => invoke<Opened>('recovery_open', { key }),
  recoveryDiscard: (key: string) => invoke<void>('recovery_discard', { key }),

  pickImage: (id: string) => invoke<ImageRef | null>('pick_image', { id }),
  addImage: (id: string, bytes: ArrayBuffer) =>
    invoke<ImageRef>('add_image', bytes, { headers: { 'x-document': id } }),
  copyImage: (from: string, media: string, to: string) => invoke<ImageRef>('copy_image', { from, media, to }),

  sheetWindow: (id: string, sheet: number, areas: Area[], known: number) =>
    invoke<CellWindow[]>('sheet_window', { id, sheet, areas, known }),
  sheetApply: (id: string, edit: Edit) => invoke<Change>('sheet_apply', { id, edit }),
  /** Fills a new workbook. The changes cannot be undone. */
  sheetSetup: (id: string, edits: Edit[]) => invoke<BookInfo>('sheet_setup', { id, edits }),
  sheetUndo: (id: string, redo: boolean) => invoke<Change>('sheet_undo', { id, redo }),
  sheetActivate: (id: string, sheet: number) => invoke<void>('sheet_activate', { id, sheet }),
  sheetDetail: (id: string, sheet: number, row: number, col: number, areas: Area[]) =>
    invoke<{ detail: Detail; stats: Stats }>('sheet_detail', { id, sheet, row, col, areas }),
  sheetText: (id: string, sheet: number, area: Area) => invoke<string>('sheet_text', { id, sheet, area }),
  sheetEdge: (id: string, sheet: number, row: number, col: number, down: number, right: number) =>
    invoke<[number, number]>('sheet_edge', { id, sheet, row, col, down, right }),
  sheetRegion: (id: string, sheet: number, row: number, col: number) =>
    invoke<Area>('sheet_region', { id, sheet, row, col }),
  sheetFilterValues: (id: string, sheet: number, col: number) =>
    invoke<[text: string, visible: boolean][]>('sheet_filter_values', { id, sheet, col }),
  sheetFind: (id: string, sheet: number, text: string, matchCase: boolean, whole: boolean) =>
    invoke<[row: number, col: number][]>('sheet_find', { id, sheet, text, matchCase, whole }),
  sheetCharts: (id: string, charts: Chart[]) => invoke<SeriesData[][]>('sheet_charts', { id, charts }),

  exportPdf: (path: string, page: PageSize) => invoke<void>('export_pdf', { path, page }),
  copyPdf: (id: string, path: string) => invoke<void>('copy_pdf', { id, path }),
  printPreview: (page: PageSize, name: string) => invoke<Opened>('print_preview', { page, name }),
};

export function asError(error: unknown): AppError {
  if (error && typeof error === 'object' && 'message' in error) {
    const { code, message } = error as { code?: unknown; message: unknown };
    return { code: typeof code === 'string' ? code : 'internal', message: String(message) };
  }
  return { code: 'internal', message: String(error) };
}

export const mediaUrl = (doc: string, media: string) => `http://nexmedia.localhost/${doc}/${media}`;
