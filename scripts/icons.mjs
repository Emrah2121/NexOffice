// Draws every icon of the app from docs/brand/icon.svg and icon-small.svg. Run it after changing them.
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';

const work = 'target/icons';
const out = 'src-tauri/icons';
rmSync(work, { recursive: true, force: true });
mkdirSync(work, { recursive: true });

function draw(name, sizes) {
  const args = ['node_modules/@tauri-apps/cli/tauri.js', 'icon', `docs/brand/${name}.svg`];
  args.push('-o', `${work}/${name}`, '-p', sizes.join(','));
  execFileSync(process.execPath, args, { stdio: ['ignore', 'ignore', 'inherit'] });
  return Object.fromEntries(sizes.map((s) => [s, readFileSync(`${work}/${name}/${s}x${s}.png`)]));
}

// The three squares turn into specks on small icons, so those show the letter alone.
const png = {
  ...draw('icon-small', [16, 20, 24, 32]),
  ...draw('icon', [40, 48, 64, 128, 256, 512]),
};

writeFileSync(`${out}/32x32.png`, png[32]);
writeFileSync(`${out}/64x64.png`, png[64]);
writeFileSync(`${out}/128x128.png`, png[128]);
writeFileSync(`${out}/128x128@2x.png`, png[256]);
writeFileSync(`${out}/icon.png`, png[512]);

// Tauri uses the first picture of the .ico for the window.
const order = [32, 16, 20, 24, 40, 48, 64, 128, 256];
const head = Buffer.alloc(6 + 16 * order.length);
head.writeUInt16LE(1, 2);
head.writeUInt16LE(order.length, 4);
let offset = head.length;
order.forEach((size, i) => {
  const at = 6 + 16 * i;
  head[at] = head[at + 1] = size % 256;
  head.writeUInt16LE(1, at + 4);
  head.writeUInt16LE(32, at + 6);
  head.writeUInt32LE(png[size].length, at + 8);
  head.writeUInt32LE(offset, at + 12);
  offset += png[size].length;
});
writeFileSync(`${out}/icon.ico`, Buffer.concat([head, ...order.map((s) => png[s])]));
