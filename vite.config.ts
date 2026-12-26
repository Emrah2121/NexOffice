import { svelte } from '@sveltejs/vite-plugin-svelte';
import { svelteTesting } from '@testing-library/svelte/vite';
import { cpSync, createReadStream, existsSync } from 'node:fs';
import { join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';
import type { Plugin } from 'vite';
import { defineConfig } from 'vitest/config';

/** Files that pdf.js loads by address: character maps, fonts, image decoders and icons. */
function pdfAssets(): Plugin {
  const root = fileURLToPath(new URL('./node_modules/pdfjs-dist/', import.meta.url));
  const FOLDERS = {
    cmaps: 'cmaps',
    standard_fonts: 'standard_fonts',
    wasm: 'wasm',
    iccs: 'iccs',
    images: 'web/images',
  };
  // The script engine is left out: documents never run code.
  const wanted = (file: string) =>
    !/quickjs|QUICKJS|nowasm/.test(file) && (!/images[\\/]./.test(file) || /annotation-/.test(file));
  let out = 'dist';
  return {
    name: 'pdf-assets',
    configResolved: (config) => void (out = join(config.root, config.build.outDir)),
    configureServer: (server) =>
      void server.middlewares.use('/pdfjs', (request, response, next) => {
        const [, folder, file] = normalize((request.url ?? '').split('?')[0]).split(/[\\/]/);
        const path = join(root, FOLDERS[folder as keyof typeof FOLDERS] ?? '-', file ?? '');
        if (!file || !existsSync(path)) return next();
        response.setHeader(
          'Content-Type',
          file.endsWith('.wasm') ? 'application/wasm' : 'application/octet-stream',
        );
        createReadStream(path).pipe(response);
      }),
    closeBundle() {
      for (const [name, from] of Object.entries(FOLDERS))
        cpSync(join(root, from), join(out, 'pdfjs', name), { recursive: true, filter: wanted });
    },
  };
}

export default defineConfig({
  plugins: [svelte(), svelteTesting(), pdfAssets()],
  clearScreen: false,
  resolve: { alias: { $lib: fileURLToPath(new URL('./src/lib', import.meta.url)) } },
  server: { port: 1420, strictPort: true, watch: { ignored: ['**/target/**', '**/src-tauri/**'] } },
  build: { target: 'chrome120', chunkSizeWarningLimit: 1200 },
  test: { environment: 'jsdom', include: ['src/**/*.test.ts'], setupFiles: ['src/test-setup.ts'] },
});
