<script lang="ts">
  import { mediaUrl } from '$lib/ipc';
  import ChartView from './ChartView.svelte';
  import { EMU, type SheetEditor } from './editor.svelte';
  import type { Layout } from './paint';
  import type { Corner, SheetObject } from './types';

  interface Props {
    editor: SheetEditor;
    place: Layout;
    objects: SheetObject[];
    width: number;
    height: number;
  }
  let { editor, place, objects, width, height }: Props = $props();
  /** Position while it is dragged, in unzoomed pixels on the sheet. */
  let moving = $state.raw<{ id: number; x: number; y: number; w: number; h: number } | null>(null);

  const frozen = $derived(editor.sheet.freeze);
  const px = (c: Corner) => ({
    x: editor.cols.offset(c.col) + Math.min(c.dx / EMU, editor.cols.size(c.col)),
    y: editor.rows.offset(c.row) + Math.min(c.dy / EMU, editor.rows.size(c.row)),
  });
  function box(o: SheetObject) {
    if (moving?.id === o.id) return moving;
    const [a, b] = [px(o.from), px(o.to)];
    return { x: a.x, y: a.y, w: Math.max(8, b.x - a.x), h: Math.max(8, b.y - a.y) };
  }
  /** Things in the frozen part stay there. */
  const panes = $derived(
    [
      [false, false],
      [true, false],
      [false, true],
      [true, true],
    ]
      .filter(([x, y]) => (!x || frozen[1]) && (!y || frozen[0]))
      .map(([x, y]) => ({
        key: `${x}${y}`,
        left: x ? place.left : place.splitX,
        top: y ? place.top : place.splitY,
        right: x ? place.splitX : width,
        bottom: y ? place.splitY : height,
        dx: x ? 0 : editor.scroll.x,
        dy: y ? 0 : editor.scroll.y,
        items: objects.filter((o) => o.from.col < frozen[1] === x && o.from.row < frozen[0] === y),
      })),
  );

  const HANDLES = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'] as const;

  function press(event: PointerEvent, o: SheetObject, handle = '') {
    if (event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    if (editor.draft) editor.commit();
    editor.object = o.id;
    editor.focusGrid();
    const element = event.currentTarget as HTMLElement;
    const start = box(o);
    const from = { x: event.clientX, y: event.clientY };
    element.setPointerCapture(event.pointerId);
    const move = (e: PointerEvent) => {
      const dx = (e.clientX - from.x) / editor.zoom;
      const dy = (e.clientY - from.y) / editor.zoom;
      if (!moving && Math.abs(dx) + Math.abs(dy) < 3) return;
      let { x, y, w, h } = start;
      if (!handle) {
        x = Math.max(0, x + dx);
        y = Math.max(0, y + dy);
      }
      if (handle.includes('e')) w = Math.max(40, w + dx);
      if (handle.includes('s')) h = Math.max(30, h + dy);
      if (handle.includes('w')) {
        const by = Math.min(Math.max(dx, -x), w - 40);
        x += by;
        w -= by;
      }
      if (handle.includes('n')) {
        const by = Math.min(Math.max(dy, -y), h - 30);
        y += by;
        h -= by;
      }
      // Pictures keep their proportions at the corners.
      if (o.image && handle.length === 2) {
        const next = (w * start.h) / start.w;
        if (handle.includes('n')) y += h - next;
        h = next;
      }
      moving = { id: o.id, x, y, w, h };
    };
    element.addEventListener('pointermove', move);
    element.addEventListener(
      'lostpointercapture',
      () => {
        element.removeEventListener('pointermove', move);
        const at = moving;
        if (!at) return;
        const to = { from: editor.corner(at.x, at.y), to: editor.corner(at.x + at.w, at.y + at.h) };
        void editor
          .apply({ do: 'moveObject', sheet: editor.index, id: o.id, ...to })
          .then(() => (moving = null));
      },
      { once: true },
    );
  }
</script>

{#each panes as pane (pane.key)}
  <div
    class="pane"
    style:left="{pane.left}px"
    style:top="{pane.top}px"
    style:width="{Math.max(0, pane.right - pane.left)}px"
    style:height="{Math.max(0, pane.bottom - pane.top)}px"
  >
    {#each pane.items as o (o.id)}
      {const b = $derived(box(o))}
      {const name = $derived(o.chart ? 'Chart' : o.image ? 'Picture' : (o.label ?? 'Object'))}
      <div
        class={['object', { selected: editor.object === o.id }]}
        role="button"
        tabindex="-1"
        aria-label={name}
        aria-pressed={editor.object === o.id}
        style:left="{place.left - pane.left + (b.x - pane.dx) * editor.zoom}px"
        style:top="{place.top - pane.top + (b.y - pane.dy) * editor.zoom}px"
        style:width="{b.w * editor.zoom}px"
        style:height="{b.h * editor.zoom}px"
        onpointerdown={(e) => press(e, o)}
      >
        {#if o.chart}
          <div class="scaled" style:transform="scale({editor.zoom})">
            <ChartView chart={o.chart} data={editor.charts[o.id] ?? []} width={b.w} height={b.h} />
          </div>
        {:else if o.image}
          <img src={mediaUrl(editor.tab.id, o.image)} alt="" draggable="false" />
        {:else}
          <div class="kept">{o.label} (kept, but not shown)</div>
        {/if}
        {#if editor.object === o.id}
          {#each HANDLES as h (h)}
            <span class="handle {h}" role="presentation" onpointerdown={(e) => press(e, o, h)}></span>
          {/each}
        {/if}
      </div>
    {/each}
  </div>
{/each}

<style>
  .pane {
    position: absolute;
    overflow: hidden;
    pointer-events: none;
  }
  .object {
    position: absolute;
    outline: 1px solid #d4d9e1;
    background: #fff;
    pointer-events: auto;
    touch-action: none;
  }
  .object:has(> img) {
    outline: 0;
    background: none;
  }
  .object.selected {
    outline: 2px solid var(--sheets);
  }
  .scaled {
    transform-origin: 0 0;
  }
  img {
    width: 100%;
    height: 100%;
  }
  .kept {
    display: grid;
    place-items: center;
    height: 100%;
    padding: 6px;
    border: 1px dashed #aab1bd;
    color: #595f6b;
    font-size: 12px;
    text-align: center;
  }
  .handle {
    position: absolute;
    width: 11px;
    height: 11px;
    margin: -5.5px;
    border: 1.5px solid var(--sheets);
    border-radius: 50%;
    background: #fff;
  }
  .nw,
  .n,
  .ne {
    top: 0;
  }
  .sw,
  .s,
  .se {
    top: 100%;
  }
  .nw,
  .w,
  .sw {
    left: 0;
  }
  .ne,
  .e,
  .se {
    left: 100%;
  }
  .n,
  .s {
    left: 50%;
    cursor: ns-resize;
  }
  .e,
  .w {
    top: 50%;
    cursor: ew-resize;
  }
  .nw,
  .se {
    cursor: nwse-resize;
  }
  .ne,
  .sw {
    cursor: nesw-resize;
  }
</style>
