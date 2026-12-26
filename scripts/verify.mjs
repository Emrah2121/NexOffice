// Runs every check that needs no window. Independent groups run side by side.
import { spawn } from 'node:child_process';

const run = (command) =>
  new Promise((done) => {
    const child = spawn(command, { shell: true });
    let output = '';
    child.stdout.on('data', (d) => (output += d));
    child.stderr.on('data', (d) => (output += d));
    child.on('close', (code) => {
      console.log(`${code === 0 ? 'ok  ' : 'FAIL'} ${command}`);
      if (code !== 0) console.log(output);
      done(code === 0);
    });
  });
const inOrder = async (commands) => {
  let ok = true;
  for (const command of commands) ok = (await run(command)) && ok;
  return ok;
};

const results = await Promise.all([
  inOrder([
    'cargo fmt --all --check',
    'cargo clippy -q --workspace --all-targets -- -D warnings',
    'cargo test -q --workspace',
  ]),
  inOrder([
    'npm run -s check',
    'npm run -s lint',
    'npm run -s format:check',
    'node scripts/licences.mjs --check',
  ]),
  inOrder(['npm test', 'npm run -s build']),
]);
process.exit(results.every(Boolean) ? 0 : 1);
