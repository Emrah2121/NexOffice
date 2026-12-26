import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { test } from 'node:test';
import { zip } from '../../scripts/sample-files.mjs';
import { fixture, launch, sleep } from './helpers.mjs';
import { makePdf } from './make-pdf.mjs';

/** Two fingers on a touchpad, through the same path in the browser as the real ones. */
async function pinch(app, scaleFactor, [x, y] = [600, 500]) {
  const gesture = { x, y, scaleFactor, relativeSpeed: 800, gestureSourceType: 'mouse' };
  await app.send('Input.synthesizePinchGesture', gesture);
  await sleep(350);
}
const level = (app) => app.eval(`parseInt(document.querySelector('[aria-label=Zoom] .level').innerText)`);
const near = (actual, wanted, what) =>
  assert.ok(Math.abs(actual - wanted) <= Math.max(2, wanted * 0.03), `${what}: ${actual}, not ${wanted}`);
/** What is under the pointer, as shares of the page. */
const under = (app, page, x, y) =>
  app.eval(
    `(() => { const r = document.querySelector(${JSON.stringify(page)}).getBoundingClientRect(); return [(${x} - r.x) / r.width, (${y} - r.y) / r.height]; })()`,
  );

test('two fingers on the touchpad zoom every document', async () => {
  const app = await launch();
  try {
    const pages = Array.from({ length: 5 }, (_, i) => ({ text: `Page ${i + 1}` }));
    writeFileSync(app.file('book.pdf'), makePdf({ pages }));
    const kinds = [
      [fixture('wps-report.docx'), '.ProseMirror', '.paper'],
      [fixture('wps-launch.pptx'), '[aria-label="Slide"] .slide', '.sheet'],
      [app.file('book.pdf'), '.page canvas', '.page[data-page-number="1"]'],
      [fixture('wps-sales.xlsx'), 'canvas', null],
    ];
    for (const [file, ready, page] of kinds) {
      app.answer(file);
      await app.key('ctrl+o');
      await app.waitFor(`document.querySelector(${JSON.stringify(ready)}) && true`, file, 15000);
      await sleep(400);
      const start = await level(app);
      await pinch(app, 2);
      near(await level(app), start * 2, `${file} enlarged`);
      if (page) {
        // The page is larger than the window now, so the point under the fingers must hold still.
        const before = await under(app, page, 640, 450);
        await pinch(app, 1.3, [640, 450]);
        const after = await under(app, page, 640, 450);
        assert.ok(
          Math.hypot(after[0] - before[0], after[1] - before[1]) < 0.02,
          `${file} moved: ${before} ${after}`,
        );
        await pinch(app, 1 / 1.3, [640, 450]);
      }
      await pinch(app, 0.5);
      near(await level(app), start, `${file} made smaller`);
      assert.equal(await app.eval('visualViewport.scale'), 1, 'the window itself keeps its size');
    }
    // Over the ribbon nothing happens.
    const before = await level(app);
    await pinch(app, 2, [600, 100]);
    assert.equal(await level(app), before);
    assert.equal(await app.eval('visualViewport.scale'), 1);
    assert.deepEqual(app.problems, []);
  } finally {
    await app.close();
  }
});

test('the pointer shows links', async () => {
  const app = await launch();
  try {
    const word = 'http://schemas.openxmlformats.org/wordprocessingml/2006/main';
    const rel = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships';
    const packages = 'http://schemas.openxmlformats.org/package/2006';
    const link = 'https://example.com/page';
    writeFileSync(
      app.file('links.docx'),
      zip({
        '[Content_Types].xml': `<Types xmlns="${packages}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>`,
        '_rels/.rels': `<Relationships xmlns="${packages}/relationships"><Relationship Id="r1" Type="${rel}/officeDocument" Target="word/document.xml"/></Relationships>`,
        'word/_rels/document.xml.rels': `<Relationships xmlns="${packages}/relationships"><Relationship Id="r1" Type="${rel}/hyperlink" Target="${link}" TargetMode="External"/></Relationships>`,
        'word/document.xml': `<w:document xmlns:w="${word}" xmlns:r="${rel}"><w:body><w:p><w:r><w:t xml:space="preserve">Before </w:t></w:r><w:hyperlink r:id="r1"><w:r><w:t>the link</w:t></w:r></w:hyperlink></w:p></w:body></w:document>`,
      }),
    );
    writeFileSync(app.file('links.pdf'), makePdf({ pages: [{ text: 'Visit the site', link }] }));
    /** The cursor at the place of an element, as the browser would show it. */
    const cursor = async (selector) => {
      const r = await app.rect(selector);
      const [x, y] = [r.x + r.width / 2, r.y + r.height / 2];
      await app.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y });
      return app.eval(`getComputedStyle(document.elementFromPoint(${x}, ${y})).cursor`);
    };
    app.answer(app.file('links.docx'));
    await app.key('ctrl+o');
    await app.waitFor(`document.querySelector('.ProseMirror a') && true`, 'the link');
    // The page is drawn again shortly after opening.
    await sleep(500);
    assert.equal(await cursor('.ProseMirror a'), 'pointer');
    await app.waitFor(
      `document.querySelector('[role=tooltip]')?.textContent === 'Ctrl+click to open ${link}'`,
      'the hint',
    );
    // On a slide: the first text gets a link.
    app.answer(fixture('wps-launch.pptx'));
    await app.key('ctrl+o');
    await app.click('[aria-label="Slide"] [data-object] p');
    await app.ribbon('Insert');
    await app.press('Link');
    await app.type(link);
    await app.key('Enter');
    // While the text is being edited, and after.
    assert.equal(await cursor('[aria-label="Slide"] [data-link]'), 'pointer');
    assert.ok(await app.eval(`document.activeElement.matches('.ProseMirror')`), 'typing goes on in the text');
    await app.key('Escape');
    assert.equal(await cursor('[aria-label="Slide"] a[href]'), 'pointer');
    app.answer(app.file('links.pdf'));
    await app.key('ctrl+o');
    await app.waitFor(`document.querySelector('.linkAnnotation a') && true`, 'the link in the PDF', 15000);
    assert.equal(await cursor('.linkAnnotation a'), 'pointer');
    assert.deepEqual(app.problems, []);
  } finally {
    await app.close();
  }
});

test('everything that can be clicked shows a hand', async () => {
  const app = await launch();
  try {
    const check = async (where, least) => {
      const { count, wrong } = await app.eval(`(() => {
        const all = [...document.querySelectorAll(
          'button, select, input:is([type=checkbox], [type=radio], [type=range]), [role=option], [role=tab], [role^=menuitem]',
        )].filter((e) => e.checkVisibility() && !e.matches(':disabled, [aria-disabled=true], .margin'));
        const wrong = all.filter((e) => [e, ...e.querySelectorAll('*')].some((x) => getComputedStyle(x).cursor !== 'pointer'));
        return { count: all.length, wrong: wrong.map((e) => e.ariaLabel || e.textContent.trim() || e.outerHTML.slice(0, 90)) };
      })()`);
      assert.deepEqual(wrong, [], where);
      assert.ok(count >= least, `${where}: only ${count} found`);
    };
    // One file, so that the recent list has a row.
    app.answer(fixture('wps-report.docx'));
    await app.key('ctrl+o');
    await app.waitFor(`document.querySelector('.ProseMirror') && true`, 'the document');
    for (const tab of ['File', 'Home', 'Insert', 'Layout', 'View']) {
      await app.ribbon(tab);
      await check(`Writer, ${tab}`, 8);
    }
    await app.click('header [role=tab]');
    await app.waitFor(`document.querySelector('.table .open') && true`, 'the recent list');
    await check('Home', 12);
    assert.equal(
      await app.eval(`getComputedStyle(document.querySelector('.table .open .name')).cursor`),
      'pointer',
    );
    // The theme button, before and after a change.
    const theme = `document.querySelector('[aria-label="Use light theme"], [aria-label="Use dark theme"]')`;
    await app.eval(`${theme}.click()`);
    await check('Home in the other theme', 12);
    for (const place of await app.eval(
      `[...document.querySelectorAll('nav button, aside button')].map((b, i) => i)`,
    )) {
      const name = await app.eval(
        `[...document.querySelectorAll('nav button, aside button')][${place}].textContent.trim()`,
      );
      if (/open/i.test(name)) continue;
      await app.eval(`[...document.querySelectorAll('nav button, aside button')][${place}].click()`);
      await sleep(80);
      await check(`Sidebar, ${name}`, 8);
    }
    await app.press('New or open');
    await check('the menu for new documents', 12);
    await app.key('Escape');
    for (const [file, ready] of [
      ['wps-sales.xlsx', 'canvas'],
      ['wps-launch.pptx', '[aria-label="Slide"] .slide'],
    ]) {
      app.answer(fixture(file));
      await app.key('ctrl+o');
      await app.waitFor(`document.querySelector(${JSON.stringify(ready)}) && true`, file);
      await check(file, 20);
    }
    assert.deepEqual(app.problems, []);
  } finally {
    await app.close();
  }
});
