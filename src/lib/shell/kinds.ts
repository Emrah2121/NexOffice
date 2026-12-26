import FileSpreadsheet from '@lucide/svelte/icons/file-spreadsheet';
import FileText from '@lucide/svelte/icons/file-text';
import FileType from '@lucide/svelte/icons/file-type';
import Presentation from '@lucide/svelte/icons/presentation';
import type { Kind } from '$lib/types';

export const KIND_ICON = {
  document: FileText,
  spreadsheet: FileSpreadsheet,
  presentation: Presentation,
  pdf: FileType,
} as const;

export const KIND_COLOR: Record<Kind, string> = {
  document: 'var(--writer)',
  spreadsheet: 'var(--sheets)',
  presentation: 'var(--slides)',
  pdf: 'var(--pdf)',
};
