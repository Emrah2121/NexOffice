import assert from 'node:assert/strict';
import { copyFileSync, readFileSync, writeFileSync } from 'node:fs';
import { test } from 'node:test';
import { fixture, launch, sleep } from './helpers.mjs';

const GRID = '.grid canvas';
const NAME = '.bar input.name';
const BAR = '[aria-label="Formula bar"]';

/** Opens the application with a clipboard of its own, so the user's stays as it is. */
async function start() {
  const app = await launch();
  await app.eval(`(() => {
    let text = '';
    Object.defineProperty(navigator, 'clipboard', { value: {
      writeText: async (t) => { text = t; }, readText: async () => text } });
  })()`);
  const go = async (range) => {
    await app.click(NAME);
    await app.key('ctrl+a');
    await app.type(range);
    await app.key('Enter');
    await app.waitFor(`document.querySelector('${NAME}').value === ${JSON.stringify(range)}`);
    await sleep(60);
  };
  const input = () => app.eval(`document.querySelector('${BAR}').value`);
  return {
    app,
    go,
    /** What a cell contains, read through the formula bar. */
    async expect(cell, text) {
      await go(cell);
      await app
        .waitFor(`document.querySelector('${BAR}').value === ${JSON.stringify(text)}`, `${cell} = ${text}`)
        .catch(async (e) => {
          throw new Error(
            `${cell} is ${JSON.stringify(await input())}, not ${JSON.stringify(text)}: ${e.message}`,
          );
        });
    },
    async fill(rows) {
      for (const row of rows) {
        for (const [i, text] of row.entries()) {
          await app.type(text);
          await app.key(i === row.length - 1 ? 'Enter' : 'Tab');
        }
      }
    },
    /** The sum in the status bar shows calculated values. */
    async sum(range, text) {
      await go(range);
      await app.waitFor(
        `document.querySelector('.stats')?.innerText.replace(/\\s+/g, ' ').includes(${JSON.stringify(`Sum ${text}`)})`,
        `sum of ${range}`,
      );
    },
  };
}

test('type, calculate, sort, undo, save, reopen', async () => {
  const { app, go, expect, fill, sum } = await start();
  try {
    await app.click('[data-create=spreadsheet]');
    await app.rect(GRID);
    await fill([
      ['Name', 'Units', 'Price'],
      ['Pears', '4', '2.5'],
      ['Apples', '10', '1.2'],
      ['Plums', '7', '3'],
    ]);
    await go('D2');
    await app.type('=B2*C2');
    await app.key('Enter');
    // Copying down moves the references.
    await go('D2');
    await app.key('ctrl+c');
    await go('D3:D4');
    await app.press('Paste');
    await app.menu('Paste');
    await expect('D4', '=B4*C4');
    await sum('D2:D4', '43');

    await go('B2');
    await app.press('Sort largest first');
    await expect('A2', 'Apples');
    await expect('D2', '=B2*C2');
    await sum('D2:D4', '43');
    await app.key('ctrl+z');
    await expect('A2', 'Pears');
    await app.key('ctrl+y');
    await expect('A2', 'Apples');

    await go('A1:D1');
    await app.key('ctrl+b');
    await app.waitFor(
      `document.querySelector('[aria-label^="Bold"]')?.getAttribute('aria-pressed') === 'true'`,
    );

    await app.ribbon('Insert');
    await go('A1:B4');
    await app.press('Column');
    await app.waitFor(
      `document.querySelectorAll('.book svg[role=img] path, .book svg[role=img] rect').length >= 3`,
      'a chart',
    );

    const file = app.file('fruit.xlsx');
    app.answer(file);
    await app.key('ctrl+s');
    await app.toast('Saved fruit.xlsx');
    await app.key('ctrl+w');
    await app.waitFor(`!document.querySelector('${GRID}')`);
    app.answer(file);
    await app.key('ctrl+o');
    await app.rect(GRID);
    await expect('A2', 'Apples');
    await sum('D2:D4', '43');
    await app.waitFor(`document.querySelectorAll('.book svg[role=img]').length === 1`, 'the saved chart');
    assert.deepEqual(app.problems, []);
  } finally {
    await app.close();
  }
});

test('sheets, rows, filter, find and replace', async () => {
  const { app, go, expect, fill } = await start();
  try {
    await app.click('[data-create=spreadsheet]');
    await app.rect(GRID);
    await fill([
      ['City', 'Sales'],
      ['Baku', '5'],
      ['Ganja', '6'],
      ['Baku', '7'],
      ['Total', '=SUM(B2:B4)'],
    ]);
    await go('A3');
    await app.press('Insert rows');
    await expect('B6', '=SUM(B2:B5)');
    await app.key('ctrl+z');
    await expect('B5', '=SUM(B2:B4)');

    await app.press('Add sheet');
    await app.waitFor(`document.querySelectorAll('[aria-label="Sheets"] [role=tab]').length === 2`);
    await app.rect(GRID);
    await go('A1');
    await app.type('=Sheet1!B5*2');
    await app.key('Enter');
    await expect('A1', '=Sheet1!B5*2');
    await app.press('Previous sheet');
    await expect('A2', 'Baku');

    // The filter panel opens from the heading.
    await go('A1:B4');
    await app.press('Filter');
    await app.waitFor(
      `document.querySelector('button[aria-label="Filter"]').getAttribute('aria-pressed') === 'true'`,
    );
    await app.key('alt+ArrowDown');
    await app.waitFor(`document.querySelector('[aria-label="Values to show"]')`, 'the filter panel');
    // Untick everything, tick one city, apply: the other rows are hidden.
    const tick = (name) =>
      app.waitFor(
        `(() => { const l = [...document.querySelectorAll('[aria-label="Values to show"] label')]
          .find((l) => l.textContent.trim() === '${name}'); l?.click(); return Boolean(l); })()`,
        `the value ${name}`,
      );
    await app.waitFor(`document.querySelectorAll('[aria-label="Values to show"] label').length === 3`);
    await tick('All');
    await tick('Ganja');
    await app.eval(
      `[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Apply').click()`,
    );
    await sleep(200);
    await go('A1');
    await app.key('ArrowDown');
    await app.waitFor(`document.querySelector('${NAME}').value === 'A3'`, 'row 2 to be hidden');
    await app.press('Filter');

    await app.key('ctrl+h');
    await app.rect('input[aria-label="Find"]');
    await app.click('input[aria-label="Find"]');
    await app.type('Baku');
    await app.waitFor(`document.querySelector('.count').innerText.includes('of 2')`);
    await app.click('input[aria-label="Replace with"]');
    await app.type('Sumqayit');
    await app.eval(
      `[...document.querySelectorAll('.find button')].find((b) => b.textContent.trim() === 'Replace all').click()`,
    );
    await app.toast('Changed 2 cells');
    await app.key('Escape');
    await expect('A2', 'Sumqayit');
    assert.deepEqual(app.problems, []);
  } finally {
    await app.close();
  }
});

test('a workbook from another program keeps its content, and CSV works', async () => {
  const { app, go, expect, sum } = await start();
  try {
    const file = app.file('sales.xlsx');
    copyFileSync(fixture('wps-sales.xlsx'), file);
    app.answer(file);
    await app.key('ctrl+o');
    await app.rect(GRID);
    await app.press('Previous sheet');
    await expect('A2', 'North');
    await go('B2');
    await app.type('20');
    await app.key('Enter');
    await expect('D2', '=B2*C2');
    await app.key('ctrl+s');
    await app.toast('Saved sales.xlsx');

    const csv = app.file('list.csv');
    writeFileSync(csv, 'name;amount\r\nÇinarə;1,5\r\n"a;b";2\r\n');
    app.answer(csv);
    await app.key('ctrl+o');
    await app.waitFor(
      `document.querySelector('header [role=tab][aria-selected=true]').textContent.includes('list.csv')`,
    );
    await expect('A2', 'Çinarə');
    await expect('A3', 'a;b');
    await sum('A2:B3', '3.5');
    await go('B4');
    await app.type('9');
    await app.key('Enter');
    await app.key('ctrl+s');
    await app.toast('Saved list.csv');
    assert.equal(readFileSync(csv, 'utf8'), 'name;amount\r\nÇinarə;1,5\r\n"a;b";2\r\n;9\r\n');
    // Saving while a cell is still open stores it too.
    await go('B5');
    await app.type('12');
    await app.key('ctrl+s');
    const wanted = 'name;amount\r\nÇinarə;1,5\r\n"a;b";2\r\n;9\r\n;12\r\n';
    for (let i = 0; i < 50 && readFileSync(csv, 'utf8') !== wanted; i++) await sleep(50);
    assert.equal(readFileSync(csv, 'utf8'), wanted);
    assert.deepEqual(app.problems, []);
  } finally {
    await app.close();
  }
});
