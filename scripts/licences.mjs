// Writes src-tauri/THIRD_PARTY_LICENSES.txt: every library in the program with its licence text.
// Run it after changing a dependency. `--check` only says whether the list is current.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const OUT = 'src-tauri/THIRD_PARTY_LICENSES.txt';
const ALLOWED =
  /^(MIT|MIT-0|Apache-2\.0|BSD-[23]-Clause|0BSD|ISC|MPL-2\.0\+?|Zlib|Unicode-3\.0|Unlicense|CC0-1\.0)$/;

const texts = (folder) =>
  readdirSync(folder)
    .filter(
      (name) => /^(licen[cs]e|copying|notice|unlicense)/i.test(name) && !/\.(rs|js|html|json)$/i.test(name),
    )
    .sort()
    .flatMap((name) => {
      try {
        return [readFileSync(join(folder, name), 'utf8').replace(/\r\n/g, '\n').trim()];
      } catch {
        return []; // a folder
      }
    });

function crates() {
  const args = [
    'metadata',
    '--format-version',
    '1',
    '--locked',
    '--filter-platform',
    'x86_64-pc-windows-msvc',
  ];
  const data = JSON.parse(execFileSync('cargo', args, { maxBuffer: 1 << 28, encoding: 'utf8' }));
  const nodes = new Map(data.resolve.nodes.map((n) => [n.id, n]));
  const packages = new Map(data.packages.map((p) => [p.id, p]));
  const queue = data.packages.filter((p) => p.name === 'nexoffice').map((p) => p.id);
  const seen = new Set(queue);
  while (queue.length) {
    for (const dep of nodes.get(queue.pop()).deps) {
      if (seen.has(dep.pkg) || !dep.dep_kinds.some((k) => k.kind === null)) continue;
      seen.add(dep.pkg);
      queue.push(dep.pkg);
    }
  }
  return [...seen]
    .map((id) => packages.get(id))
    .filter((p) => p.source)
    .map((p) => ({
      name: `${p.name} ${p.version}`,
      licence: p.license,
      authors: p.authors.join(', '),
      texts: texts(dirname(p.manifest_path)),
    }));
}

function modules() {
  const { packages } = JSON.parse(readFileSync('package-lock.json', 'utf8'));
  return Object.entries(packages)
    .filter(([path, p]) => path && !p.dev && !p.optional && existsSync(path))
    .map(([path, p]) => ({
      name: `${path.split('node_modules/').at(-1)} ${p.version}`,
      licence: p.license,
      authors: '',
      texts: [
        ...texts(path),
        ...(path.endsWith('pdfjs-dist')
          ? ['standard_fonts', 'wasm', 'cmaps', 'iccs'].flatMap((folder) => texts(join(path, folder)))
          : []),
      ],
    }));
}

const all = [...modules(), ...crates()].sort((a, b) => a.name.localeCompare(b.name, 'en'));
const refused = all.filter(
  ({ licence }) =>
    !licence
      ?.replace(/[()]/g, '')
      .split(/ AND /)
      .every((part) => part.split(/ OR | ?\/ ?/).some((l) => ALLOWED.test(l.trim()))),
);
if (refused.length) {
  console.error('Licences to look at:', refused.map((p) => `${p.name}: ${p.licence}`).join('; '));
  process.exit(1);
}

const shared = new Map();
for (const p of all) for (const text of p.texts) shared.set(text, [...(shared.get(text) ?? []), p.name]);
const RULE = `\n\n${'='.repeat(80)}\n`;
const list = all.map(
  (p) => `${p.name}: ${p.licence}${p.texts.length ? '' : ` (${p.authors || 'no notice file'})`}`,
);
const output = `NexOffice contains the open-source libraries below. Each keeps its own licence.\n\n${list.join('\n')}${[
  ...shared,
]
  .map(([text, names]) => `${RULE}${names.join(', ')}\n\n${text}`)
  .join('')}\n`;

if (process.argv.includes('--check')) {
  if (!existsSync(OUT) || readFileSync(OUT, 'utf8') !== output) {
    console.error(`${OUT} is out of date. Run: node scripts/licences.mjs`);
    process.exit(1);
  }
} else {
  writeFileSync(OUT, output);
  console.log(
    `${all.length} libraries, ${shared.size} licence texts, ${Math.round(output.length / 1024)} KB`,
  );
}
