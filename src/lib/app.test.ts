import { beforeEach, expect, test } from 'vitest';
import { backend, callsTo, openedDoc } from '../test-backend';
import { app, registerEditor } from './app.svelte';
import { feedback } from './feedback.svelte';

let resumeSave: (() => void) | null = null;

beforeEach(() => {
  app.tabs = [];
  app.activeId = null;
  feedback.toasts = [];
  registerEditor('document', async () => ({
    create: () => ({ content: () => 'the text', commands: () => [] }),
    View: (() => ({})) as never,
  }));
  backend.doc_open = ({ path }) => openedDoc(null, { path: path as string, name: 'a.docx' });
  backend.doc_new = () => openedDoc();
  backend.doc_save = ({ path }) => ({ path, name: 'a.docx', format: 'docx', warnings: [] });
});

test('opening the same file twice shows the open tab', async () => {
  await app.open('C:\\a.docx');
  app.showHome();
  await app.open('c:\\A.docx');
  expect(app.tabs).toHaveLength(1);
  expect(app.activeId).toBe(app.tabs[0].id);
});

test('saving a new document asks for a place, then writes there', async () => {
  backend.pick_save = () => 'C:\\a.docx';
  await app.create('document');
  const tab = app.tabs[0];
  tab.touch();
  expect(await app.save(tab)).toBe(true);
  expect(callsTo('doc_save')[0]).toMatchObject({
    path: 'C:\\a.docx',
    content: 'the text',
    overwriteChanges: false,
  });
  expect(tab.dirty).toBe(false);
  expect(tab.path).toBe('C:\\a.docx');
});

test('typing while a save runs keeps the document marked as changed', async () => {
  await app.open('C:\\a.docx');
  const tab = app.tabs[0];
  tab.touch();
  backend.doc_save = ({ path }) =>
    new Promise((done) => (resumeSave = () => done({ path, name: 'a.docx', format: 'docx', warnings: [] })));
  const saving = app.save(tab);
  await expect.poll(() => resumeSave).toBeTruthy();
  tab.touch();
  resumeSave?.();
  await saving;
  expect(tab.dirty).toBe(true);
});

test('saving waits for unfinished edits, and stops when one is refused', async () => {
  let fine = true;
  registerEditor('document', async () => ({
    create: (t) => ({
      content: () => 'the text',
      commands: () => [],
      finish: async () => {
        await Promise.resolve();
        t.touch();
        return fine;
      },
    }),
    View: (() => ({})) as never,
  }));
  await app.open('C:\\a.docx');
  const tab = app.tabs[0];
  expect(await app.save(tab)).toBe(true);
  expect(tab.dirty).toBe(false);
  fine = false;
  expect(await app.save(tab)).toBe(false);
  expect(callsTo('doc_save')).toHaveLength(1);
  expect(tab.saving).toBe(false);
  // An edit that was still open counts as a change when the document closes.
  fine = true;
  tab.dirty = false;
  const closing = app.close(tab);
  await expect.poll(() => feedback.question).toBeTruthy();
  feedback.question?.answer(null);
  expect(await closing).toBe(false);
  expect(app.tabs).toHaveLength(1);
});

test('closing a document that never opened completely does nothing', async () => {
  let half!: (typeof app.tabs)[number];
  registerEditor('document', async () => ({
    create: (t) => {
      half = t;
      return Promise.reject({ code: 'damaged', message: 'No' });
    },
    View: (() => ({})) as never,
  }));
  await app.open('C:\\a.docx');
  expect(app.tabs).toHaveLength(0);
  expect(await app.close(half)).toBe(true);
});

test('a file changed by another program is only overwritten on request', async () => {
  await app.open('C:\\a.docx');
  const tab = app.tabs[0];
  tab.touch();
  backend.doc_save = ({ overwriteChanges, path }) => {
    if (!overwriteChanges) throw { code: 'changed_on_disk', message: 'changed' };
    return { path, name: 'a.docx', format: 'docx', warnings: [] };
  };
  const cancelled = app.save(tab);
  await expect.poll(() => feedback.question).toBeTruthy();
  feedback.question?.answer(null);
  expect(await cancelled).toBe(false);
  expect(tab.dirty).toBe(true);
  const forced = app.save(tab);
  await expect.poll(() => feedback.question).toBeTruthy();
  feedback.question?.answer('overwrite');
  expect(await forced).toBe(true);
});

test('closing asks about changes, and cancel keeps the document', async () => {
  await app.open('C:\\a.docx');
  const tab = app.tabs[0];
  tab.touch();
  const kept = app.close(tab);
  await expect.poll(() => feedback.question).toBeTruthy();
  feedback.question?.answer(null);
  expect(await kept).toBe(false);
  expect(app.tabs).toHaveLength(1);
  const discarded = app.close(tab);
  await expect.poll(() => feedback.question).toBeTruthy();
  feedback.question?.answer('discard');
  expect(await discarded).toBe(true);
  expect(app.tabs).toHaveLength(0);
  expect(callsTo('doc_save')).toHaveLength(0);
});

test('recovery copies are written only after changes, and retried after a failure', async () => {
  await app.open('C:\\a.docx');
  const tab = app.tabs[0];
  await app.snapshot();
  expect(callsTo('doc_snapshot')).toHaveLength(0);
  tab.touch();
  await app.snapshot(); // no handler: fails
  backend.doc_snapshot = () => null;
  await app.snapshot();
  await app.snapshot();
  expect(callsTo('doc_snapshot')).toHaveLength(2);
});

test('errors from the core reach the user', async () => {
  backend.doc_open = () => {
    throw { code: 'corrupt', message: 'The file is damaged.' };
  };
  await app.open('C:\\bad.docx');
  expect(app.tabs).toHaveLength(0);
  expect(feedback.toasts.at(-1)?.message).toBe('The file is damaged.');
});
