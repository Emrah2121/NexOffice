// Installs the built package for this user, works with it, uninstalls it and checks what is left.
// Usage: npm run tauri build, then node scripts/install-test.mjs
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const { version } = JSON.parse(readFileSync('package.json', 'utf8'));
const setup = resolve(`target/release/bundle/nsis/NexOffice_${version}_x64-setup.exe`);
const folder = join(process.env.LOCALAPPDATA, 'NexOffice');
const program = join(folder, 'nexoffice.exe');
const TYPES = 'docx docm dotx txt xlsx xlsm xltx ods csv pptx pptm potx pdf'.split(' ');
const UNINSTALL = 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\NexOffice';

const reg = (key, ...rest) => {
  try {
    const options = { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] };
    return execFileSync('reg', ['query', key, ...rest], options);
  } catch {
    return null;
  }
};
const powershell = (...args) =>
  execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', ...args], {
    encoding: 'utf8',
  }).trim();
/** Everything Windows knows about the file types, to compare before and after. */
const associations = () =>
  TYPES.map((type) => [
    reg(`HKCU\\Software\\Classes\\.${type}`, '/s'),
    reg(`HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.${type}\\UserChoice`),
  ]);
const defaults = () => TYPES.map((type) => reg(`HKCU\\Software\\Classes\\.${type}`, '/ve'));
const say = (text) => console.log(`ok   ${text}`);
const until = async (check, what) => {
  for (let i = 0; i < 200; i++) {
    if (check()) return;
    await sleep(100);
  }
  throw new Error(`Timed out: ${what}`);
};

if (existsSync(folder) || reg(UNINSTALL)) {
  console.error('NexOffice is already installed. This test would remove it, so it stops here.');
  process.exit(1);
}
process.env.NEXOFFICE_EXE = program;
const { launch, sleep } = await import('./app-driver.mjs');
const shortcuts = powershell(
  '-Command',
  "[Environment]::GetFolderPath('Programs') + '\\NexOffice.lnk'; [Environment]::GetFolderPath('Desktop') + '\\NexOffice.lnk'",
).split(/\r?\n/);
const before = associations();
const defaultsBefore = defaults();
const documents = mkdtempSync(join(tmpdir(), 'nexoffice-install-'));
const file = (name) => join(documents, name);

let installed = false;
let app;
try {
  installed = true;
  execFileSync(setup, ['/S']);
  await until(() => existsSync(program) && reg(UNINSTALL), 'installation');
  await until(() => shortcuts.every(existsSync), 'shortcuts');
  assert.deepEqual(readdirSync(folder).sort(), [
    'THIRD_PARTY_LICENSES.txt',
    'nexoffice.exe',
    'uninstall.exe',
  ]);
  assert.match(reg(UNINSTALL), new RegExp(`DisplayVersion\\s+REG_SZ\\s+${version.replaceAll('.', '\\.')}`));
  say(
    `installed ${(statSync(program).size / 1048576).toFixed(1)} MB from ${(statSync(setup).size / 1048576).toFixed(1)} MB, with both shortcuts`,
  );

  const details = powershell(
    '-Command',
    `(Get-Item '${program}').VersionInfo | ForEach-Object { $_.ProductName, $_.ProductVersion, $_.FileDescription -join '|' }`,
  );
  assert.equal(details, `NexOffice|${version}|NexOffice`);
  say('version details');

  assert.deepEqual(defaults(), defaultsBefore);
  for (const type of TYPES) {
    const list = reg(`HKCU\\Software\\Classes\\.${type}\\OpenWithProgids`);
    assert.match(list, /NexOffice\.(Document|Workbook|Presentation|Pdf)/, type);
  }
  assert.ok(
    reg('HKCU\\Software\\Classes\\NexOffice.Document\\shell\\open\\command').includes(`"${program}" "%1"`),
  );
  say('offered under "Open with" for all types; the default programs are unchanged');

  // Started the way Explorer does it, with a file.
  copyFileSync('tests/fixtures/wps-report.docx', file('report.docx'));
  app = await launch({ args: [file('report.docx')] });
  await app.waitFor(`document.querySelector('.ProseMirror')?.textContent.length > 50`, 'the document', 20000);
  say(`started with a document in ${Math.round(performance.now() - app.startedAt)} ms`);

  const dialog = (path) =>
    powershell('-File', 'scripts/file-dialog.ps1', '-Root', String(app.child.pid), '-Path', path);
  const shows = (text) =>
    app.waitFor(`document.body.innerText.includes(${JSON.stringify(text)})`, text, 20000);
  await app.click('.ProseMirror p');
  await app.type('Installed and working. ');
  await app.key('ctrl+shift+s');
  dialog(file('copy'));
  await until(() => existsSync(file('copy.docx')), 'the saved document');
  await shows('copy.docx');
  say('saved through the Windows dialog, which added the file type');

  await app.eval(
    `[...document.querySelectorAll('.ribbon-tabs [role=tab]')].find((t) => t.textContent.trim() === 'File').click()`,
  );
  await app.click('button[aria-label="Export PDF"]');
  dialog(file('copy.pdf'));
  await until(() => existsSync(file('copy.pdf')), 'the PDF');
  assert.equal(readFileSync(file('copy.pdf')).subarray(0, 5).toString(), '%PDF-');
  say('exported a PDF');

  await app.key('ctrl+o');
  dialog(file('copy.pdf'));
  await app.waitFor(`document.querySelector('.textLayer span') && true`, 'the PDF in the reader', 20000);
  await shows('Installed and working.');
  say('opened the PDF through the Windows dialog, with the new text in it');
  assert.deepEqual(app.problems, []);
  await app.close();
  app = null;
} finally {
  await app?.close().catch(() => {});
  if (installed && existsSync(join(folder, 'uninstall.exe'))) {
    execFileSync(join(folder, 'uninstall.exe'), ['/S']);
    await until(() => !existsSync(folder) && !reg(UNINSTALL), 'removal');
  }
}
await sleep(500);
assert.ok(!shortcuts.some(existsSync), 'shortcuts are gone');
assert.deepEqual(associations(), before);
for (const key of ['Classes\\NexOffice.Document', 'Classes\\NexOffice.Pdf', 'NexOffice']) {
  assert.equal(reg(`HKCU\\Software\\${key}`), null, key);
}
assert.equal(reg('HKCU\\Software\\RegisteredApplications', '/v', 'NexOffice'), null);
assert.ok(existsSync(file('copy.docx')));
say(
  'uninstalled: program, shortcuts and registry entries are gone, file types are as before, documents remain',
);
rmSync(documents, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
