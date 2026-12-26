import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { launch as start, sleep } from '../../scripts/app-driver.mjs';

export { sleep };
export const fixture = (name) => resolve('tests/fixtures', name);

/** Starts the app with a scratch folder. `answers` queues the next file dialog result. */
export async function launch(options = {}) {
  const folder = mkdtempSync(join(tmpdir(), 'nexoffice-files-'));
  const dialogs = join(folder, 'dialog.json');
  const app = await start({ ...options, env: { NEXOFFICE_DIALOG_FILE: dialogs, ...options.env } });
  await app.waitFor(`document.querySelector('.app') && true`, 'the home screen', 15000);
  app.file = (name) => join(folder, name);
  app.answer = (...paths) => writeFileSync(dialogs, JSON.stringify(paths));
  app.label = (name) => `[aria-label=${JSON.stringify(name)}]`;
  app.press = (name) => app.click(`button${app.label(name)}`);
  app.ribbon = async (name) => {
    await app.eval(
      `[...document.querySelectorAll('.ribbon-tabs [role=tab]')].find((t) => t.textContent.trim() === ${JSON.stringify(name)}).click()`,
    );
  };
  app.menu = async (text) => {
    const box = await app.waitFor(
      `(() => { const e = [...document.querySelectorAll('[role^=menuitem]')].find((m) => m.textContent.includes(${JSON.stringify(text)}));
        if (!e) return null; e.scrollIntoView({ block: 'nearest' }); const r = e.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`,
      `menu item ${text}`,
    );
    await app.clickAt(box.x, box.y);
  };
  app.toast = (text) =>
    app.waitFor(
      `[...document.querySelectorAll('[role=status], [role=alert], .toast')].some((t) => t.textContent.includes(${JSON.stringify(text)}))`,
      `message "${text}"`,
      20000,
    );
  app.title = () =>
    app.eval(`document.querySelector('header [role=tab][aria-selected=true]')?.textContent.trim()`);
  /** For looking into a failure: NEXOFFICE_SHOTS=folder keeps a picture of the last state. */
  app.last = async () => {
    if (process.env.NEXOFFICE_SHOTS)
      await app.screenshot(join(process.env.NEXOFFICE_SHOTS, `${Date.now()}.png`));
  };
  const close = app.close;
  app.close = async (settings) => {
    await app.last().catch(() => {});
    await close(settings);
    if (!settings?.keepData)
      rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
  };
  return app;
}
