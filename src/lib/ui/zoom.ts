import { tick } from 'svelte';

/**
 * The zoom after a Ctrl+wheel event. Two fingers on a touchpad arrive as such events too, in many
 * small steps that say exactly how far the fingers moved; a mouse wheel moves by whole tenths.
 */
export function nextZoom(event: WheelEvent, zoom: number, min = 0.25, max = 4): number {
  const { deltaY } = event;
  if (!deltaY) return zoom;
  const next = isNotch(event)
    ? Math.round((zoom - Math.sign(deltaY) * 0.1) * 10) / 10
    : zoom * Math.exp(-deltaY / 100);
  return Math.min(max, Math.max(min, next));
}
export const isNotch = (event: WheelEvent) => event.deltaMode !== 0 || Math.abs(event.deltaY) >= 50;

/** Runs `change`, which resizes `page`, and scrolls so that the point under the pointer stays there. */
export async function zoomAround(
  event: WheelEvent,
  scroller: HTMLElement,
  page: HTMLElement,
  change: () => void,
) {
  const { clientX, clientY } = event;
  const before = page.getBoundingClientRect();
  change();
  await tick();
  const after = page.getBoundingClientRect();
  const moved = (at: number, start: number, size: number, newStart: number, newSize: number) =>
    newStart + ((at - start) / size) * newSize - at;
  scroller.scrollBy({
    left: moved(clientX, before.left, before.width, after.left, after.width),
    top: moved(clientY, before.top, before.height, after.top, after.height),
    behavior: 'instant',
  });
}
