import { registerEditor } from './app.svelte';

// Loaded on first use, so that starting NexOffice stays light.
registerEditor('document', () => import('./writer'));
registerEditor('spreadsheet', () => import('./sheets'));
registerEditor('presentation', () => import('./slides'));
registerEditor('pdf', () => import('./pdf'));
