import { afterEach, expect, test, vi } from 'vitest';
import { parsePages, turn } from './pages';

test('page ranges are read, and nonsense is refused', () => {
  expect(parsePages('1-3, 8', 10)).toEqual([1, 2, 3, 8]);
  expect(parsePages('4', 10)).toEqual([4]);
  expect(parsePages('9-', 10)).toEqual([9, 10]);
  expect(parsePages('-2; 2', 10)).toEqual([1, 2]);
  for (const bad of ['', '0', '11', '3-1', '1 2', 'a', '1,,2', '-', '1--3']) {
    expect(parsePages(bad, 10), bad).toBeNull();
  }
});

test('turning stays between 0 and 270', () => {
  expect(turn(270, 90)).toBe(0);
  expect(turn(0, -90)).toBe(270);
});

afterEach(() => vi.unstubAllGlobals());

test('a part that arrives in pieces is put together', async () => {
  vi.stubGlobal('DOMMatrix', class {});
  const { read, ChangedError } = await import('./source');
  const file = Uint8Array.from({ length: 100 }, (_, i) => i);
  const asked: string[] = [];
  vi.stubGlobal('fetch', async (_: string, init: { headers: { Range: string } }) => {
    asked.push(init.headers.Range);
    const [from, to] = init.headers.Range.slice(6).split('-').map(Number);
    // Like the core, which limits how much it sends at once.
    const body = file.slice(from, Math.min(to + 1, from + 30));
    return new Response(body, { status: 206, headers: { 'Content-Range': `bytes ${from}-${to}/100` } });
  });
  const { signal } = new AbortController();
  expect([...(await read('u', 10, 80, signal))]).toEqual([...file.slice(10, 80)]);
  expect(asked).toEqual(['bytes=10-79', 'bytes=40-79', 'bytes=70-79']);
  vi.stubGlobal('fetch', async () => new Response(null, { status: 409 }));
  await expect(read('u', 0, 5, signal)).rejects.toBeInstanceOf(ChangedError);
});
