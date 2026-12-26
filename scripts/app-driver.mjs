// Drives the built application through the WebView2 debugging port.
// Uses temporary profile and data folders, so the user's own data is never touched.
import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

export const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

const freePort = () =>
  new Promise((done, fail) => {
    const server = createServer();
    server.once('error', fail);
    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address();
      server.close(() => done(port));
    });
  });

export function appPath() {
  return resolve(process.env.NEXOFFICE_EXE ?? 'target/debug/nexoffice.exe');
}

export async function launch({ args = [], dataDir, env = {} } = {}) {
  const port = await freePort();
  const root = dataDir ?? mkdtempSync(join(tmpdir(), 'nexoffice-e2e-'));
  const started = performance.now();
  const child = spawn(appPath(), args, {
    env: {
      ...process.env,
      NEXOFFICE_DATA_DIR: join(root, 'data'),
      WEBVIEW2_USER_DATA_FOLDER: join(root, 'webview'),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} ${process.env.NEXOFFICE_BROWSER_ARGS ?? ''}`,
      ...env,
    },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  let output = '';
  child.stdout.on('data', (d) => (output += d));
  child.stderr.on('data', (d) => (output += d));
  let exited = false;
  child.once('exit', () => (exited = true));

  let target;
  for (let i = 0; i < 300 && !target; i++) {
    if (exited) throw new Error(`The app exited early.\n${output}`);
    try {
      const pages = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      target = pages.find((p) => p.type === 'page' && p.url.includes('tauri.localhost'));
    } catch {
      /* not listening yet */
    }
    if (!target) await sleep(50);
  }
  if (!target) {
    child.kill();
    throw new Error(`No page appeared.\n${output}`);
  }

  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((done, fail) => {
    socket.onopen = done;
    socket.onerror = fail;
  });
  let next = 0;
  const waiting = new Map();
  const problems = [];
  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    if (message.id) {
      const { done, fail } = waiting.get(message.id);
      waiting.delete(message.id);
      if (message.error) fail(new Error(message.error.message));
      else done(message.result);
    } else if (message.method === 'Runtime.exceptionThrown') {
      const d = message.params.exceptionDetails;
      problems.push(d.exception?.description ?? d.text);
    } else if (message.method === 'Log.entryAdded' && message.params.entry.level === 'error') {
      problems.push(`${message.params.entry.text} ${message.params.entry.url ?? ''}`);
    } else if (message.method === 'Runtime.consoleAPICalled' && message.params.type === 'error') {
      problems.push(message.params.args.map((a) => a.value ?? a.description).join(' '));
    }
  };
  socket.onclose = () => {
    for (const { fail } of waiting.values()) fail(new Error('The app closed.'));
    waiting.clear();
  };
  const send = (method, params = {}) =>
    new Promise((done, fail) => {
      const id = ++next;
      waiting.set(id, { done, fail });
      socket.send(JSON.stringify({ id, method, params }));
    });
  await Promise.all([send('Runtime.enable'), send('Log.enable'), send('Page.enable')]);

  const app = {
    root,
    child,
    problems,
    send,
    startedAt: started,
    output: () => output,
    async eval(expression) {
      const { result, exceptionDetails } = await send('Runtime.evaluate', {
        expression: `(async () => (${expression}))()`,
        awaitPromise: true,
        returnByValue: true,
        userGesture: true,
      });
      if (exceptionDetails) {
        throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
      }
      return result.value;
    },
    async waitFor(expression, label = expression, timeout = 8000) {
      const end = performance.now() + timeout;
      let last;
      while (performance.now() < end) {
        try {
          last = await app.eval(expression);
          if (last) return last;
        } catch (error) {
          last = error;
        }
        await sleep(40);
      }
      throw new Error(`Timed out waiting for: ${label} (last: ${last})`);
    },
    async rect(selector) {
      return app.waitFor(
        `(() => { const e = document.querySelector(${JSON.stringify(selector)}); if (!e) return null;
          e.scrollIntoView({ block: 'nearest', inline: 'nearest' }); const r = e.getBoundingClientRect();
          return r.width ? { x: r.x, y: r.y, width: r.width, height: r.height } : null; })()`,
        selector,
      );
    },
    async mouse(type, x, y, extra = {}) {
      await send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1, ...extra });
    },
    async clickAt(x, y, extra = {}) {
      await app.mouse('mouseMoved', x, y, { button: 'none' });
      await app.mouse('mousePressed', x, y, extra);
      await app.mouse('mouseReleased', x, y, extra);
    },
    async click(selector, extra) {
      const r = await app.rect(selector);
      await app.clickAt(r.x + r.width / 2, r.y + r.height / 2, extra);
    },
    async doubleClickAt(x, y) {
      await app.clickAt(x, y);
      await app.clickAt(x, y, { clickCount: 2 });
    },
    async drag(from, to, steps = 6) {
      await app.mouse('mouseMoved', from.x, from.y, { button: 'none' });
      await app.mouse('mousePressed', from.x, from.y);
      for (let i = 1; i <= steps; i++) {
        const x = from.x + ((to.x - from.x) * i) / steps;
        const y = from.y + ((to.y - from.y) * i) / steps;
        await app.mouse('mouseMoved', x, y, { buttons: 1 });
      }
      await app.mouse('mouseReleased', to.x, to.y);
    },
    async type(text) {
      await send('Input.insertText', { text });
    },
    /** Presses a key such as "Enter" or "ctrl+shift+z". */
    async key(combo) {
      const parts = combo.split('+');
      const key = parts.pop();
      const has = (m) => parts.includes(m);
      const modifiers = (has('alt') ? 1 : 0) | (has('ctrl') ? 2 : 0) | (has('shift') ? 8 : 0);
      const codes = {
        Enter: 13,
        Escape: 27,
        Tab: 9,
        Backspace: 8,
        Delete: 46,
        ArrowLeft: 37,
        ArrowUp: 38,
        ArrowRight: 39,
        ArrowDown: 40,
        Home: 36,
        End: 35,
        PageUp: 33,
        PageDown: 34,
        F2: 113,
        F5: 116,
      };
      const letter = key.length === 1;
      const params = {
        key: letter && has('shift') ? key.toUpperCase() : key,
        code: letter ? (/\d/.test(key) ? `Digit${key}` : `Key${key.toUpperCase()}`) : key,
        windowsVirtualKeyCode: codes[key] ?? key.toUpperCase().charCodeAt(0),
        modifiers,
        ...(key === 'Enter' && !modifiers ? { text: '\r' } : {}),
      };
      await send('Input.dispatchKeyEvent', { type: params.text ? 'keyDown' : 'rawKeyDown', ...params });
      await send('Input.dispatchKeyEvent', { type: 'keyUp', ...params, text: undefined });
    },
    async screenshot(file) {
      const { data } = await send('Page.captureScreenshot', { format: 'png' });
      writeFileSync(file, Buffer.from(data, 'base64'));
    },
    async close({ keepData = false } = {}) {
      socket.close();
      if (!exited) {
        child.kill();
        for (let i = 0; i < 60 && !exited; i++) await sleep(50);
      }
      if (!keepData && !dataDir) {
        for (let i = 0; i < 20; i++) {
          try {
            rmSync(root, { recursive: true, force: true });
            break;
          } catch {
            await sleep(150);
          }
        }
      }
    },
  };
  return app;
}
