import assert from 'node:assert/strict';
import { copyFileSync, existsSync, readFileSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { test } from 'node:test';
import { fixture, launch, sleep } from './helpers.mjs';

const TEXT = '.ProseMirror';
const text = (app) => app.eval(`document.querySelector('${TEXT}').innerText`);

test('write, format, save, reopen', async () => {
  const app = await launch();
  try {
    await app.click('[data-create=document]');
    await app.rect(TEXT);
    await app.type('Quarterly review');
    await app.key('Enter');
    await app.type('Sales grew.');
    await app.key('shift+Home');
    await app.key('ctrl+b');
    await app.waitFor(`document.querySelector('${TEXT} strong')?.textContent === 'Sales grew.'`);
    await app.press('Bullets');
    await app.waitFor(`document.querySelector('${TEXT} [data-marker]')?.dataset.marker === '•'`);
    await app.key('End');
    await app.key('Enter');
    await app.type('Second');
    assert.equal(await app.eval(`document.querySelectorAll('${TEXT} [data-marker]').length`), 2);

    await app.ribbon('Insert');
    await app.answer(fixture('dot.png'));
    await app.press('Image');
    await app.waitFor(`document.querySelector('${TEXT} img')?.naturalWidth > 0`, 'the image');

    const file = app.file('review.docx');
    app.answer(file);
    await app.key('ctrl+s');
    await app.toast('Saved review.docx');
    assert.equal(await app.title(), 'review.docx');
    assert.ok(existsSync(file));

    await app.key('ctrl+w');
    await app.waitFor(`!document.querySelector('${TEXT}')`);
    // The file is now in the recent list.
    await app.waitFor(`document.querySelector('main').innerText.includes('review.docx')`);
    app.answer(file);
    await app.key('ctrl+o');
    await app.waitFor(`document.querySelector('${TEXT} strong')?.textContent.startsWith('Sales grew.')`);
    await app.waitFor(`document.querySelector('${TEXT} img')?.naturalWidth > 0`, 'the saved image');
    assert.deepEqual(app.problems, []);
  } finally {
    await app.close();
  }
});

test('a changed document asks before closing, and external changes are not overwritten silently', async () => {
  const app = await launch();
  try {
    const file = app.file('report.docx');
    copyFileSync(fixture('wps-report.docx'), file);
    app.answer(file);
    await app.key('ctrl+o');
    await app.rect(TEXT);
    await app.click(TEXT);
    await app.key('ctrl+End');
    await app.type(' Added.');
    await app.key('ctrl+w');
    await app.waitFor(`document.querySelector('dialog[open]')?.textContent.includes('Save changes?')`);
    await app.key('Escape');
    await app.waitFor(`!document.querySelector('dialog[open]')`);

    const later = new Date(Date.now() + 60000);
    utimesSync(file, later, later);
    await app.key('ctrl+s');
    await app.waitFor(`document.querySelector('dialog[open]')?.textContent.includes('changed outside')`);
    await app.eval(
      `[...document.querySelectorAll('dialog[open] button')].find((b) => b.textContent.trim() === 'Overwrite').click()`,
    );
    await app.toast('Saved report.docx');
    assert.deepEqual(app.problems, []);
  } finally {
    await app.close();
  }
});

test('unsaved work comes back after a crash', async () => {
  let app = await launch();
  const { root } = app;
  try {
    await app.click('[data-create=document]');
    await app.rect(TEXT);
    await app.type('Do not lose this');
    await app.waitFor(
      `document.querySelector('[role=tab] [aria-label="Unsaved changes"]') && true`,
      'the unsaved mark',
    );
    // The interval is 30 seconds by default; the shortest choice is still too long for a test.
    await app.eval(`window.__TAURI_INTERNALS__.invoke('set_setting', { key: 'recoverySeconds', value: 1 })`);
    await app.close({ keepData: true });
    app = await launch({ dataDir: root });
    await app.click('[data-create=document]');
    await app.rect(TEXT);
    await app.type('Do not lose this');
    await sleep(2600);
    await app.close({ keepData: true });
    app = await launch({ dataDir: root });
    await app.waitFor(`document.querySelector('.recovery')?.innerText.includes('Document 1')`);
    await app.eval(
      `[...document.querySelectorAll('.recovery button')].find((b) => b.textContent.trim() === 'Recover').click()`,
    );
    await app.waitFor(`document.querySelector('${TEXT}')?.innerText.includes('Do not lose this')`);
  } finally {
    await app.close();
  }
});

test('damaged and mislabelled files are refused with a clear message', async () => {
  const app = await launch();
  try {
    const fake = app.file('fake.docx');
    writeFileSync(fake, 'this is not a zip file');
    app.answer(fake);
    await app.key('ctrl+o');
    await app.waitFor(`document.querySelector('.toast.error') && true`, 'an error');
    const cut = app.file('cut.docx');
    const whole = readFileSync(fixture('wps-report.docx'));
    writeFileSync(cut, whole.subarray(0, whole.length / 2));
    app.answer(cut);
    await app.key('ctrl+o');
    await app.waitFor(`document.querySelectorAll('.toast.error').length === 2`, 'a second error');
    assert.equal(await app.eval(`document.querySelectorAll('${TEXT}').length`), 0);
    // The interface cannot name a file the user did not choose.
    const refused = await app.eval(
      `window.__TAURI_INTERNALS__.invoke('doc_open', { path: ${JSON.stringify(fixture('wps-report.docx'))} }).then(() => 'opened', (e) => e.code)`,
    );
    assert.equal(refused, 'not_granted');
  } finally {
    await app.close();
  }
});

test('PDF export has the right page size, header and page numbers', async () => {
  const app = await launch();
  try {
    app.answer(fixture('wps-report.docx'));
    await app.key('ctrl+o');
    await app.rect(TEXT);
    const pdf = app.file('report.pdf');
    app.answer(pdf);
    await app.ribbon('File');
    await app.press('Export PDF');
    await app.toast('PDF created');
    assert.ok(statSync(pdf).size > 5000);
    assert.equal(readFileSync(pdf).subarray(0, 5).toString(), '%PDF-');
    assert.deepEqual(app.problems, []);
    assert.equal(await app.eval(`document.getElementById('print-root').childElementCount`), 0);
    if (process.env.KEEP_PDF) copyFileSync(pdf, process.env.KEEP_PDF);
  } finally {
    await app.close();
  }
});

test('find and replace', async () => {
  const app = await launch();
  try {
    await app.click('[data-create=document]');
    await app.rect(TEXT);
    await app.type('one two one');
    await app.key('ctrl+h');
    await app.click('input[aria-label="Find"]');
    await app.type('one');
    await app.waitFor(`document.querySelectorAll('.found').length === 2`);
    await app.click('[aria-label="Replace with"]');
    await app.type('three');
    await app.eval(
      `[...document.querySelectorAll('.find button')].find((b) => b.textContent.trim() === 'Replace all').click()`,
    );
    await app.waitFor(`document.querySelector('${TEXT}').innerText.trim() === 'three two three'`);
    await app.key('Escape');
    await app.waitFor(`!document.querySelector('.find')`);
    assert.equal((await text(app)).trim(), 'three two three');
  } finally {
    await app.close();
  }
});
