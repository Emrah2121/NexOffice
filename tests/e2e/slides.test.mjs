import assert from 'node:assert/strict';
import { copyFileSync, readFileSync, statSync } from 'node:fs';
import { test } from 'node:test';
import { fixture, launch, sleep } from './helpers.mjs';

const CANVAS = '[aria-label="Slide"]';
const slides = (app) => app.eval(`document.querySelectorAll('[aria-label=Slides] [role=option]').length`);
/** Text on the slide being edited, or on a thumbnail. */
const text = (app, index) =>
  app.eval(
    index === undefined
      ? `document.querySelector('${CANVAS} .slide').innerText`
      : `document.querySelectorAll('[aria-label=Slides] .slide')[${index}].innerText`,
  );
/** Middle of an object on the slide, by its place in the drawing order. */
const middle = async (app, index) => {
  const r = await app.eval(
    `(() => { const r = document.querySelectorAll('${CANVAS} [data-object]')[${index}].getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height }; })()`,
  );
  return { ...r, cx: r.x + r.w / 2, cy: r.y + r.h / 2 };
};

test('write, draw, move, undo, save, reopen and present', async () => {
  const app = await launch();
  try {
    await app.click('[data-create=presentation]');
    await app.rect(`${CANVAS} .slide`);
    let box = await middle(app, 0);
    await app.clickAt(box.cx, box.cy);
    await app.waitFor(`document.activeElement?.getAttribute('aria-label') === 'Slide text'`, 'the cursor');
    await app.type('Quarterly review');
    await app.key('Escape');
    assert.match(await text(app, 0), /Quarterly review/, 'the thumbnail follows');

    await app.press('New slide');
    assert.equal(await slides(app), 2);
    box = await middle(app, 1);
    await app.clickAt(box.cx, box.cy);
    await app.type('Sales rose');
    await app.key('Enter');
    await app.key('Tab');
    await app.type('mostly in spring');
    await app.key('Escape');
    const markers = await app.eval(
      `[...document.querySelectorAll('${CANVAS} p[data-marker]')].map((p) => p.dataset.marker)`,
    );
    assert.deepEqual(markers, ['•', '•']);

    // Draw a shape, type into it, drag it, and take the drag back.
    await app.ribbon('Insert');
    await app.press('Shape');
    await app.press('Star');
    const sheet = await app.rect(`${CANVAS} .slide`);
    const at = (x, y) => ({ x: sheet.x + sheet.width * x, y: sheet.y + sheet.height * y });
    await app.drag(at(0.6, 0.5), at(0.8, 0.85));
    assert.equal(await app.eval(`document.querySelectorAll('${CANVAS} [data-object]').length`), 3);
    await app.key('F2');
    await app.type('Best');
    await app.key('Escape');
    const before = await middle(app, 2);
    await app.drag({ x: before.cx, y: before.cy }, { x: before.cx - 90, y: before.cy - 40 });
    const after = await middle(app, 2);
    assert.ok(after.x < before.x - 70, 'the shape moved');
    await app.press('Undo');
    assert.ok(Math.abs((await middle(app, 2)).x - before.x) < 1, 'undo puts it back');

    const file = app.file('review.pptx');
    app.answer(file);
    await app.key('ctrl+s');
    await app.toast('Saved review.pptx');
    assert.ok(statSync(file).size > 5000);
    await app.key('ctrl+w');
    app.answer(file);
    await app.key('ctrl+o');
    await app.rect(`${CANVAS} .slide`);
    assert.equal(await slides(app), 2);
    assert.match(await text(app, 1), /Sales rose\s+mostly in spring\s+Best/);

    // The show covers the whole window. Escape leaves it on the slide that was showing.
    await app.key('F5');
    await app.waitFor(`document.querySelector('.show')?.innerText.includes('Quarterly review')`, 'the show');
    await app.key('ArrowRight');
    await app.waitFor(`document.querySelector('.show')?.innerText.includes('Sales rose')`, 'slide 2');
    await app.key('Escape');
    await app.waitFor(`!document.querySelector('.show')`, 'the end of the show');
    assert.match(await text(app), /Sales rose/);
    assert.deepEqual(app.problems, []);
  } finally {
    await app.close();
  }
});

test('open a WPS file, reorder, change the theme, export to PDF and keep the rest', async () => {
  const app = await launch();
  try {
    const file = app.file('launch.pptx');
    copyFileSync(fixture('wps-launch.pptx'), file);
    app.answer(file);
    await app.key('ctrl+o');
    await app.rect(`${CANVAS} .slide`);
    assert.equal(await slides(app), 3);
    assert.match(await text(app, 0), /Launch plan/);
    // Move the first slide down with the keyboard.
    await app.eval(`document.querySelector('[aria-label=Slides] [aria-selected=true]').focus()`);
    await app.key('ctrl+ArrowDown');
    await sleep(100);
    assert.match(await text(app, 1), /Launch plan/);
    await app.ribbon('Design');
    await app.press('Themes');
    await app.press('Forest theme');
    await app.key('ctrl+s');
    await app.toast('Saved launch.pptx');
    const pdf = app.file('launch.pdf');
    app.answer(pdf);
    await app.ribbon('File');
    await app.press('Export PDF');
    await app.toast('PDF created');
    const pages = readFileSync(pdf, 'latin1').match(/\/Type\s*\/Page\b/g);
    assert.equal(pages?.length, 3, 'one page for each slide');
    await app.key('ctrl+w');
    app.answer(file);
    await app.key('ctrl+o');
    await app.rect(`${CANVAS} .slide`);
    assert.match(await text(app, 1), /Launch plan/);
    assert.deepEqual(app.problems, []);
  } finally {
    await app.close();
  }
});
