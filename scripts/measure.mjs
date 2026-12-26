// Measures start time, open and save times and memory of a built NexOffice.
// Usage: node scripts/build-e2e.mjs --release && node scripts/measure.mjs
import { execFile } from 'node:child_process';
import { copyFileSync, mkdtempSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { promisify } from 'node:util';
import { makePdf } from '../tests/e2e/make-pdf.mjs';
import { docx, xlsx } from './sample-files.mjs';

process.env.NEXOFFICE_EXE ??= resolve('target/release/nexoffice.exe');
const { appPath, launch, sleep } = await import('./app-driver.mjs');
const run = promisify(execFile);
const folder = mkdtempSync(join(tmpdir(), 'nexoffice-measure-'));
const dialogs = join(folder, 'dialog.json');
const answer = (path) => writeFileSync(dialogs, JSON.stringify([path]));
const MB = (n) => `${Math.round(n / 1048576)} MB`;
const rows = [];
const note = (what, ...values) => {
  rows.push([what, ...values]);
  console.log([what, ...values].join(' | '));
};

async function read(app) {
  const script = ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'scripts/process-memory.ps1'];
  const { stdout } = await run('powershell', [...script, '-Root', String(app.child.pid)]);
  return JSON.parse(stdout);
}
/** Waits until the program is quiet, then reads its memory. */
async function memory(app, what, time) {
  await sleep(3500);
  const m = await read(app);
  const spent = time ? `${Math.round(time)} ms` : '';
  note(what, spent, MB(m.workingSet), MB(m.privateBytes), MB(m.core), m.processes);
}
const start = (options) => launch({ ...options, env: { NEXOFFICE_DIALOG_FILE: dialogs } });
const READY = `document.querySelector('[data-create=document]') && true`;

/** Each document gets a fresh start, so that the numbers do not mix. */
async function document(what, file, ready, extra) {
  const app = await start();
  try {
    await app.waitFor(READY, 'home', 20000);
    await sleep(500);
    const before = performance.now();
    if (file) {
      answer(file);
      await app.key('ctrl+o');
    } else {
      await app.click('[data-create=document]');
    }
    await app.waitFor(ready, what, 60000);
    await memory(app, what, performance.now() - before);
    await extra?.(app);
    if (app.problems.length) console.log('PROBLEMS', app.problems);
  } finally {
    await app.close();
  }
}
const make = (name, bytes) => {
  const path = join(folder, name);
  writeFileSync(path, bytes);
  return path;
};

const only = process.argv[2];
const jobs = {
  async start() {
    let app = await start();
    await app.waitFor(READY, 'home', 20000);
    const { root } = app;
    const first = performance.now() - app.startedAt;
    await app.close({ keepData: true });
    const times = [];
    for (let i = 0; i < 5; i++) {
      app = await start({ dataDir: root });
      await app.waitFor(READY, 'home', 20000);
      times.push(performance.now() - app.startedAt);
      if (i < 4) await app.close({ keepData: true });
    }
    times.sort((a, b) => a - b);
    note('Start, new profile', `${Math.round(first)} ms`);
    note('Start, median of 5', `${Math.round(times[2])} ms`);
    await memory(app, 'Idle on the home screen');
    const before = await read(app);
    await sleep(8000);
    const used = (await read(app)).cpu - before.cpu;
    note('Processor time in 8 idle seconds', `${used} ms`);
    await app.close();
  },
  async writer() {
    const text = `document.querySelector('.ProseMirror') && true`;
    await document('Writer, new document', null, text);
    await document(
      'Writer, 100 pages',
      make('a.docx', docx(1200)),
      `document.querySelector('.ProseMirror')?.textContent.includes('1200. ')`,
      save('.docx'),
    );
  },
  async sheets() {
    const grid = `document.querySelector('canvas') && document.querySelector('[aria-label="Status bar"]') && true`;
    await document('Sheets, 10,000 cells', make('s.xlsx', xlsx(1000, 10)), grid);
    await document('Sheets, 500,000 cells', make('b.xlsx', xlsx(25000, 20)), grid, save('.xlsx'));
  },
  async slides() {
    const file = make('p.pptx', '');
    copyFileSync(resolve('tests/fixtures/wps-launch.pptx'), file);
    await document(
      'Slides, 3 slides',
      file,
      `document.querySelector('[aria-label="Slide"] .slide') && true`,
      async (app) => {
        for (let i = 0; i < 47; i++) await app.key('ctrl+d');
        await app.waitFor(`document.querySelector('[aria-label="Status bar"]').innerText.includes('of 50')`);
        await memory(app, 'Slides, 50 slides');
      },
    );
  },
  async pdf() {
    const pages = Array.from({ length: 500 }, (_, i) => ({
      text: `Page ${i + 1}\n${'words and more words\n'.repeat(18)}`,
    }));
    const file = make('big.pdf', makePdf({ pages, filler: 100_000 }));
    await document(
      `PDF, 500 pages, ${MB(statSync(file).size)}`,
      file,
      `document.querySelector('.textLayer span') && true`,
      async (app) => {
        for (let i = 0; i < 60; i++) {
          await app.eval(`document.querySelector('.container').scrollBy(0, 1500)`);
          await sleep(50);
        }
        await memory(app, 'The same PDF after reading 80 pages');
      },
    );
  },
};
const save = (extension) => async (app) => {
  const path = join(folder, `saved${extension}`);
  answer(path);
  const before = performance.now();
  await app.key('ctrl+shift+s');
  await app.waitFor(`document.body.innerText.includes('Saved saved')`, 'saving', 60000);
  note(`   saving it`, `${Math.round(performance.now() - before)} ms`);
};

try {
  console.log(`${appPath()}, ${(statSync(appPath()).size / 1048576).toFixed(1)} MB`);
  console.log('What | Time | Private working set | Private bytes | Of which core process | Processes');
  for (const [name, job] of Object.entries(jobs)) if (!only || only === name) await job();
} finally {
  rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}
