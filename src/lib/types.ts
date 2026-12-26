export type Kind = 'document' | 'spreadsheet' | 'presentation' | 'pdf';
export type Format = 'docx' | 'docm' | 'txt' | 'xlsx' | 'xlsm' | 'csv' | 'ods' | 'pptx' | 'pptm' | 'pdf';

export interface RecentFile {
  path: string;
  name: string;
  kind: Kind;
  openedAt: number;
  pinned: boolean;
  size: number | null;
}

export interface RecoveryRecord {
  key: string;
  title: string;
  kind: Kind;
  original: string | null;
  savedAt: number;
}

export interface Boot {
  version: string;
  settings: Record<string, unknown>;
  recent: RecentFile[];
  recovery: RecoveryRecord[];
  files: string[];
}

export interface Opened<T = unknown> {
  id: string;
  kind: Kind;
  format: Format;
  path: string | null;
  name: string;
  readOnly: boolean;
  dirty: boolean;
  warnings: string[];
  content: T;
}

export interface Saved {
  path: string;
  name: string;
  format: Format;
  warnings: string[];
}

export interface FileInfo {
  path: string;
  size: number;
  modifiedAt: number | null;
  createdAt: number | null;
  readOnly: boolean;
}

export interface ImageRef {
  media: string;
  width: number;
  height: number;
}

/** Millimetres. */
export interface PageSize {
  width: number;
  height: number;
}

export interface AppError {
  code: string;
  message: string;
}

export const KIND_LABEL: Record<Kind, string> = {
  document: 'Document',
  spreadsheet: 'Spreadsheet',
  presentation: 'Presentation',
  pdf: 'PDF',
};
