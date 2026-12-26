import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { copyFileSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { test } from 'node:test';
import { fixture, launch, sleep } from './helpers.mjs';
import { makePdf } from './make-pdf.mjs';

const HOLDER = '[role=document][aria-label=Document]';
const status = `document.querySelector('[aria-label="Status bar"]').innerText`;
const onPage = (app, n) => app.waitFor(`${status}.includes('Page ${n} of')`, `page ${n}`);
const drawn = (app, n) =>
  app.waitFor(
    `document.querySelector('.page[data-page-number="${n}"] .textLayer span') && document.querySelector('.page[data-page-number="${n}"] canvas') && true`,
    `page ${n} drawn`,
  );
/** Width and height of a page on screen. */
const size = (app, n) =>
  app.eval(
    `(() => { const r = document.querySelector('.page[data-page-number="${n}"]').getBoundingClientRect(); return [r.width, r.height]; })()`,
  );
const press = (app, text) =>
  app.eval(
    `[...document.querySelectorAll('dialog[open] button')].find((b) => b.textContent.trim() === ${JSON.stringify(text)}).click()`,
  );
async function open(app, name, bytes) {
  writeFileSync(app.file(name), bytes);
  app.answer(app.file(name));
  await app.key('ctrl+o');
  await app.rect(HOLDER);
}

test('read, search, zoom, rotate, select, follow links and print', async () => {
  const app = await launch();
  try {
    const pages = Array.from({ length: 40 }, (_, i) => ({ text: `Page number ${i + 1}\nsome words here` }));
    pages[2].text = 'Needle one\nneedle two';
    pages[30] = { text: 'A wide page with a Needle', size: [842, 595] };
    pages[0] = { text: 'Jump to chapter two', jump: 20 };
    pages[1] = { text: 'Visit the site', link: 'https://example.com/a' };
    // The filler makes the file larger than what is read at first.
    await open(app, 'book.pdf', makePdf({ pages, headings: ['Start', 'Second'], filler: 40_000 }));
    await drawn(app, 1);
    await onPage(app, 1);

    // Moving around: by field, thumbnail, link, contents.
    await app.click('[aria-label="Page number"]');
    await app.type('31');
    await app.key('Enter');
    await onPage(app, 31);
    await drawn(app, 31);
    const [wide, low] = await size(app, 31);
    assert.ok(wide > low * 1.3, 'pages keep their own shape');
    await app.click('[aria-label="Page 30"]');
    await onPage(app, 30);
    await app.eval(`document.querySelector('.thumbs').scrollTop = 0`);
    await app.click('[aria-label="Page 1"]');
    await drawn(app, 1);
    await app.click('.page[data-page-number="1"] .linkAnnotation a');
    await onPage(app, 20);
    await app.press('Contents');
    await app.eval(
      `[...document.querySelectorAll('.contents button')].find((b) => b.textContent === 'Second').click()`,
    );
    await onPage(app, 2);
    // A web link asks first and never loads inside the window.
    await drawn(app, 2);
    await app.click('.page[data-page-number="2"] .linkAnnotation a');
    await app.waitFor(`document.querySelector('dialog[open]')?.innerText.includes('https://example.com/a')`);
    await app.key('Escape');

    // Search reaches pages that were never drawn.
    await app.key('ctrl+f');
    await app.type('needle');
    await app.waitFor(`document.querySelector('.find .count')?.textContent.trim() === '1 of 3'`, '3 matches');
    await app.key('Enter');
    await app.key('Enter');
    await onPage(app, 31);
    await app.press('Match case');
    await app.waitFor(`document.querySelector('.find .count')?.textContent.trim() === '1 of 1'`, '1 match');
    await app.key('Escape');

    // Zoom and rotation.
    await app.click('[aria-label="Page number"]');
    await app.type('31');
    await app.key('Enter');
    await onPage(app, 31);
    await app.press('Fit page');
    await app.waitFor(
      `document.querySelector('.page[data-page-number="31"]').getBoundingClientRect().height < document.querySelector('${HOLDER}').clientHeight`,
    );
    await app.key('ctrl+1');
    await app.waitFor(`${status}.includes('100%')`, '100%');
    const [real] = await size(app, 31);
    assert.ok(Math.abs(real - (842 * 96) / 72) < 3, `actual size is ${real}`);
    await app.press('Rotate right');
    await sleep(200);
    const [w, h] = await size(app, 31);
    assert.ok(h > w * 1.3, 'the page is turned');
    await app.press('Rotate left');

    // Text can be marked, and Ctrl+A reaches every page.
    await app.eval(
      `(() => { window.copied = []; navigator.clipboard.writeText = async (t) => void window.copied.push(t); })()`,
    );
    await app.eval(`document.querySelector('${HOLDER}').focus()`);
    await app.key('ctrl+a');
    await app.eval(`document.execCommand('copy')`);
    const all = await app.waitFor(`window.copied[0]`, 'the text of the document');
    assert.match(all, /Page number 5[\s\S]*Page number 40/);
    await app.eval(`document.getSelection().removeAllRanges()`);

    // Printing fills the print layout with the chosen pages, each in its own size.
    await app.eval(
      `window.print = () => { window.printed = [...document.querySelectorAll('#print-root img')].map((i) => [i.naturalWidth, i.naturalHeight, i.style.width]); }`,
    );
    await app.key('ctrl+p');
    await app.rect('dialog[open] input');
    await app.type('1, 31');
    await press(app, 'Continue');
    const printed = await app.waitFor(`window.printed`, 'the printout');
    assert.deepEqual(
      printed.map((p) => p[2]),
      ['595pt', '842pt'],
    );
    assert.ok(printed[0][0] > 1600, 'sharp enough for paper');
    assert.equal(await app.eval(`document.querySelectorAll('#print-root img').length`), 0);

    // Memory: only the pages near the visible one are drawn.
    const canvases = await app.eval(`document.querySelectorAll('.pdfViewer canvas').length`);
    assert.ok(canvases <= 12, `${canvases} pages are drawn`);
    assert.deepEqual(app.problems, []);
  } finally {
    await app.close();
  }
});

test('protected, damaged and changed files', async () => {
  const app = await launch();
  try {
    await open(app, 'secret.pdf', makePdf({ pages: [{ text: 'Hidden words' }], password: 'open sesame' }));
    await app.rect('dialog[open] input[type=password]');
    await app.type('wrong');
    await app.key('Enter');
    await app.waitFor(`document.querySelector('dialog[open]')?.innerText.includes('not right')`);
    await app.type('open sesame');
    await app.key('Enter');
    await drawn(app, 1);
    assert.match(await app.eval(`document.querySelector('.textLayer').innerText`), /Hidden words/);

    writeFileSync(app.file('bad.pdf'), '%PDF-1.7\nnothing useful follows');
    app.answer(app.file('bad.pdf'));
    await app.key('ctrl+o');
    await app.toast('This PDF is damaged');

    // Another program replaces the file while it is being read.
    const pages = Array.from({ length: 30 }, (_, i) => ({ text: `Old ${i + 1}` }));
    await open(app, 'moving.pdf', makePdf({ pages, filler: 60_000 }));
    // The PDF from before stays on screen until this one is open.
    await app.waitFor(`document.querySelector('.textLayer')?.innerText.includes('Old 1')`, 'the old file');
    await sleep(50);
    writeFileSync(app.file('moving.pdf'), makePdf({ pages: [{ text: 'New' }] }));
    await app.click('[aria-label="Page number"]');
    // A page in the middle: the first and the last ones have been read already.
    await app.type('15');
    await app.key('Enter');
    await app.toast('Another program changed this file');
    await app.eval(
      `[...document.querySelectorAll('.toast button')].find((b) => b.textContent.trim() === 'Open again').click()`,
    );
    await app.waitFor(`document.querySelector('.textLayer')?.innerText.includes('New')`, 'the new file');
  } finally {
    await app.close();
  }
});

test('the preview of each editor opens in the viewer and can be kept', async () => {
  const app = await launch();
  try {
    for (const [name, words] of [
      ['wps-report.docx', 'Quarterly report'],
      ['wps-sales.xlsx', '121.9'],
      ['wps-launch.pptx', 'Launch plan'],
    ]) {
      const file = app.file(name);
      copyFileSync(fixture(name), file);
      app.answer(file);
      await app.key('ctrl+o');
      await app.waitFor(
        `document.querySelectorAll('header [role=tab]').length && document.querySelector('.ribbon-tabs') && true`,
      );
      await app.ribbon('File');
      await app.press('Preview');
      await drawn(app, 1);
      const text = await app.eval(`document.querySelector('.textLayer').innerText`);
      assert.ok(text.includes(words), `${name}: ${text}`);
      const kept = app.file(`${name}.pdf`);
      app.answer(kept);
      await app.press('Save a copy');
      await app.toast('Copy saved');
      assert.ok(statSync(kept).size > 5000);
      assert.equal(readFileSync(kept).subarray(0, 5).toString(), '%PDF-');
      await app.key('ctrl+w');
      await app.key('ctrl+w');
      await app.rect('[data-create=document]');
      await app.eval(`document.querySelectorAll('.toast button[aria-label]').forEach((b) => b.click())`);
    }
    assert.deepEqual(app.problems, []);
  } finally {
    await app.close();
  }
});

test('scanned pages do not fill the memory', async () => {
  const app = await launch();
  try {
    // An A4 page scanned at 200 dpi.
    const [width, height] = [1654, 2339];
    const picture = await app.eval(`(() => {
      const c = Object.assign(document.createElement('canvas'), { width: ${width}, height: ${height} });
      const x = c.getContext('2d');
      x.fillStyle = '#fff'; x.fillRect(0, 0, c.width, c.height);
      x.fillStyle = '#c00'; x.fillRect(0, 0, c.width, 700);
      return c.toDataURL('image/jpeg').split(',')[1];
    })()`);
    const scan = { width, height, data: Buffer.from(picture, 'base64') };
    const pages = Array.from({ length: 40 }, (_, i) => ({ text: `Scan ${i + 1}` }));
    const memory = () => {
      const args = ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'scripts/process-memory.ps1'];
      const text = execFileSync('powershell', [...args, '-Root', String(app.child.pid)], {
        encoding: 'utf8',
      });
      return Math.round(JSON.parse(text).privateBytes / 1024 / 1024);
    };
    await open(app, 'scan.pdf', makePdf({ pages, scan }));
    await drawn(app, 1);
    await sleep(1500);
    const opened = memory();
    // Nothing is drawn while nobody touches the document. An endless redraw kept the processor busy.
    const redrawn = await app.eval(`new Promise((done) => {
      let count = 0;
      const watch = new MutationObserver((list) => {
        for (const { addedNodes } of list) for (const e of addedNodes) if (e.tagName === 'CANVAS') count++;
      });
      watch.observe(document.querySelector('.container'), { subtree: true, childList: true });
      setTimeout(() => { watch.disconnect(); done(count); }, 2000);
    })`);
    assert.equal(redrawn, 0, 'canvases drawn while idle');
    for (const page of [8, 16, 24, 32, 40]) {
      await app.eval(`document.querySelector('.container').scrollTo(0,
        document.querySelector('.page[data-page-number="${page}"]').offsetTop)`);
      await drawn(app, page);
    }
    const read = memory();
    // The picture is really there.
    const red = await app.eval(`(() => {
      const c = document.querySelector('.page[data-page-number="40"] canvas');
      return [...c.getContext('2d').getImageData(Math.floor(c.width / 2), Math.floor(c.height * 0.02), 1, 1).data];
    })()`);
    assert.ok(red[0] > 180 && red[1] < 40, `the picture is drawn: ${red}`);
    // Pages that fast scrolling leaves half drawn are freed too.
    const box = `document.querySelector('.container')`;
    for (let i = 0; i <= 60; i++) {
      await app.eval(`${box}.scrollTo(0, ${box}.scrollHeight * ${i / 60})`);
      await sleep(25);
    }
    await sleep(1000);
    const kept = await app.eval(
      `[...document.querySelectorAll('.page[data-page-number]')].filter((p) => p.querySelector('canvas')).map((p) => p.dataset.pageNumber)`,
    );
    assert.ok(kept.length <= 3, `drawn pages after scrolling: ${kept}`);
    assert.ok(opened < 700 && read < 700, `${opened} MB after opening, ${read} MB after reading`);
    assert.deepEqual(app.problems, []);
  } finally {
    await app.close();
  }
});
