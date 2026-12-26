import assert from 'node:assert/strict';
import { copyFileSync, mkdtempSync, renameSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fixture, launch, sleep } from './helpers.mjs';

// The first tab is the home screen.
const TABS = `[...document.querySelectorAll('header [role=tab]')].slice(1).map((t) => t.textContent.trim())`;

test('files from the command line, tabs, recent and pinned files', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'nexoffice-args-'));
  const names = ['wps-report.docx', 'wps-sales.xlsx', 'wps-launch.pptx'];
  const files = names.map((name) => join(folder, name));
  names.forEach((name, i) => copyFileSync(fixture(name), files[i]));
  let app = await launch({ args: files });
  const { root } = app;
  try {
    // Every kind opens, each in its own tab, and Ctrl+Tab goes through them from every editor.
    await app.waitFor(`${TABS}.length === 3`, 'three tabs');
    assert.deepEqual(await app.eval(TABS), names);
    await app.key('ctrl+Tab'); // home
    await app.key('ctrl+Tab');
    await app.waitFor(
      `document.querySelector('header [role=tab][aria-selected=true]')?.textContent.trim() === '${names[0]}'`,
    );
    for (const name of names.slice(1)) {
      await app.key('ctrl+Tab');
      await app.waitFor(
        `document.querySelector('header [role=tab][aria-selected=true]')?.textContent.trim() === '${name}'`,
        name,
      );
      await app.waitFor(`document.activeElement !== document.body`, 'the keyboard in the document');
    }
    // Nothing can lead the window away from the application.
    await app.eval(
      `(() => { location.href = 'https://example.invalid/'; window.open('https://example.invalid/'); })()`,
    );
    await sleep(400);
    assert.match(await app.eval('location.href'), /^http:\/\/tauri\.localhost\//);
    for (let i = 0; i < 3; i++) await app.key('ctrl+w');
    await app.press(`Pin ${names[1]}`);
    await app.rect(`[aria-label="Unpin ${names[1]}"]`);

    // Pins and the list survive a restart. A file that is gone gives a message.
    await app.close({ keepData: true });
    renameSync(files[0], join(folder, 'moved.docx'));
    app = await launch({ dataDir: root });
    const list = `[...document.querySelectorAll('.table .name')].map((n) => n.textContent)`;
    await app.waitFor(`${list}.length === 3`, 'the list of files');
    assert.equal((await app.eval(list))[0], names[1], 'the pinned file comes first');
    await app.eval(
      `[...document.querySelectorAll('.table .open')].find((b) => b.textContent.includes('${names[0]}')).click()`,
    );
    await app.waitFor(`document.querySelector('.toast.error') && true`, 'a message');
    await app.eval(
      `[...document.querySelectorAll('.table .open')].find((b) => b.textContent.includes('${names[1]}')).click()`,
    );
    await app.waitFor(`${TABS}.length === 1`, 'the pinned file opens');

    // The search palette finds commands and files.
    await app.key('ctrl+k');
    await app.type('launch');
    await app.waitFor(
      `document.querySelector('dialog[open], [role=dialog]')?.innerText.includes('${names[2]}')`,
    );
    await app.key('Enter');
    await app.waitFor(`${TABS}.length === 2`, 'the found file opens');
  } finally {
    await app.close();
    rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
  }
});
