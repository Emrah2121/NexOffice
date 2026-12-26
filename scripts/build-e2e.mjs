// Builds the application with its bundled interface and scripted file dialogs, for tests.
import { execSync } from 'node:child_process';

const profile = process.argv.includes('--release') ? ' --release' : '';
execSync('npx vite build', { stdio: ['ignore', 'ignore', 'inherit'] });
execSync(`cargo build -q -p nexoffice --features tauri/custom-protocol,e2e${profile}`, { stdio: 'inherit' });
