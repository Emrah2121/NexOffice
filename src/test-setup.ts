import { cleanup } from '@testing-library/svelte';
import { afterEach, beforeEach, vi } from 'vitest';
import { resetBackend } from './test-backend';

vi.mock('@tauri-apps/api/core', async () => ({ invoke: (await import('./test-backend')).invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen: async () => () => undefined }));
vi.mock('@tauri-apps/api/window', () => {
  const window = {
    show: vi.fn(async () => undefined),
    destroy: vi.fn(async () => undefined),
    minimize: vi.fn(async () => undefined),
    toggleMaximize: vi.fn(async () => undefined),
    close: vi.fn(async () => undefined),
    isMaximized: async () => false,
    onResized: async () => () => undefined,
    onCloseRequested: async () => () => undefined,
  };
  return { getCurrentWindow: () => window };
});

// jsdom does no layout.
Element.prototype.scrollIntoView ??= () => undefined;
Range.prototype.getClientRects ??= () => [] as unknown as DOMRectList;
Range.prototype.getBoundingClientRect ??= () => new DOMRect();
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.open = true;
};
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  this.open = false;
};

beforeEach(resetBackend);
afterEach(cleanup);
