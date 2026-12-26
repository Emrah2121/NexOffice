import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import App from './App.svelte';
import { app } from './lib/app.svelte';
import { backend, BOOT, callsTo, openedDoc } from './test-backend';
import './lib/editors';

const recent = {
  path: 'C:\\Docs\\Plan.docx',
  name: 'Plan.docx',
  kind: 'document' as const,
  openedAt: Date.now(),
  pinned: false,
  size: 2048,
};

test('home lists recent files, and creating a document opens an editor', async () => {
  backend.boot = () => ({ ...BOOT, recent: [recent] });
  backend.doc_new = () => openedDoc();
  render(App);
  expect(await screen.findByText('Plan.docx')).toBeTruthy();
  await userEvent.click(screen.getByRole('button', { name: 'New document' }));
  expect(await screen.findByRole('textbox', { name: 'Document text' }, { timeout: 8000 })).toBeTruthy();
  expect(callsTo('doc_new')[0]).toEqual({ kind: 'document', name: 'Document 1' });
  await app.close(app.tabs[0]);
}, 15000);

test('Ctrl+K opens the search palette', async () => {
  render(App);
  await screen.findByRole('tab', { name: /NexOffice/ });
  await userEvent.keyboard('{Control>}k{/Control}');
  expect(app.searchOpen).toBe(true);
  app.searchOpen = false;
});
