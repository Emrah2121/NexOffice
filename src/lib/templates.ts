import type { Kind } from './types';

export interface TemplateInfo {
  id: string;
  kind: Kind;
  name: string;
  description: string;
}

/** Template contents live with their editors, so this list costs nothing to load. */
export const TEMPLATES: TemplateInfo[] = [
  { id: 'letter', kind: 'document', name: 'Letter', description: 'Formal letter with sender and recipient' },
  { id: 'report', kind: 'document', name: 'Report', description: 'Title, summary, sections and a table' },
  { id: 'resume', kind: 'document', name: 'Résumé', description: 'One-page work history' },
  { id: 'minutes', kind: 'document', name: 'Meeting notes', description: 'Agenda, decisions and actions' },
  {
    id: 'budget',
    kind: 'spreadsheet',
    name: 'Monthly budget',
    description: 'Income, costs and what is left',
  },
  { id: 'invoice', kind: 'spreadsheet', name: 'Invoice', description: 'Line items with tax and total' },
  { id: 'schedule', kind: 'spreadsheet', name: 'Project schedule', description: 'Tasks, owners and dates' },
  { id: 'pitch', kind: 'presentation', name: 'Pitch', description: 'Problem, solution, market and ask' },
  {
    id: 'status',
    kind: 'presentation',
    name: 'Status update',
    description: 'Progress, risks and next steps',
  },
];
