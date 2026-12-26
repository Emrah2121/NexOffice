<script lang="ts">
  import { mediaUrl } from '$lib/ipc';
  import { css } from './color';
  import { outlines } from './shapes';
  import type { Look, Obj } from './types';

  let { object, look }: { object: Obj; look: Look } = $props();
  const id = $props.id();
  const shapes = $derived(outlines(object));
  const fill = $derived(object.kind === 'shape' ? object.fill : undefined);
  const line = $derived(object.line);
  const DASHES: Record<string, number[]> = {
    dot: [1, 3],
    sysDot: [1, 1],
    dash: [4, 3],
    sysDash: [3, 1],
    lgDash: [8, 3],
    dashDot: [4, 3, 1, 3],
    sysDashDot: [3, 1, 1, 1],
    lgDashDot: [8, 3, 1, 3],
    lgDashDotDot: [8, 3, 1, 3, 1, 3],
    sysDashDotDot: [3, 1, 1, 1, 1, 1],
  };
  const paint = $derived.by(() => {
    if (!fill || fill.kind === 'none') return 'none';
    return fill.kind === 'solid' ? css(fill.color, look.theme) : `url(#${id}-fill)`;
  });
  /** End points of a gradient that reaches the corners at its angle. */
  const axis = $derived.by(() => {
    if (fill?.kind !== 'gradient') return { x1: 0, y1: 0, x2: 0, y2: 0 };
    const t = (fill.angle * Math.PI) / 180;
    const { w, h } = object;
    const half = (Math.abs(w * Math.cos(t)) + Math.abs(h * Math.sin(t))) / 2;
    return {
      x1: w / 2 - half * Math.cos(t),
      y1: h / 2 - half * Math.sin(t),
      x2: w / 2 + half * Math.cos(t),
      y2: h / 2 + half * Math.sin(t),
    };
  });
</script>

<svg
  width={Math.max(object.w, 0.01)}
  height={Math.max(object.h, 0.01)}
  style:transform="scale({object.flipH ? -1 : 1},{object.flipV ? -1 : 1})"
  aria-hidden="true"
>
  <defs>
    {#if fill?.kind === 'gradient'}
      {#if fill.radial}
        <radialGradient id="{id}-fill" r="0.71">
          {#each fill.stops as [at, color], i (i)}<stop
              offset={at}
              stop-color={css(color, look.theme)}
            />{/each}
        </radialGradient>
      {:else}
        <linearGradient id="{id}-fill" gradientUnits="userSpaceOnUse" {...axis}>
          {#each fill.stops as [at, color], i (i)}<stop
              offset={at}
              stop-color={css(color, look.theme)}
            />{/each}
        </linearGradient>
      {/if}
    {:else if fill?.kind === 'image'}
      <pattern id="{id}-fill" width="1" height="1">
        <image
          href={mediaUrl(look.doc, fill.media)}
          width={object.w}
          height={object.h}
          preserveAspectRatio="none"
        />
      </pattern>
    {/if}
    {#if line?.head || line?.tail}
      <marker
        id="{id}-arrow"
        viewBox="0 0 10 10"
        refX="7"
        refY="5"
        markerWidth={line.width < 2 ? 6 : 4}
        markerHeight={line.width < 2 ? 6 : 4}
        orient="auto-start-reverse"
      >
        <path d="M0,0L10,5L0,10Z" fill={css(line.color, look.theme)} />
      </marker>
    {/if}
  </defs>
  {#each shapes as shape, i (i)}
    <path
      d={shape.d}
      fill={shape.open ? 'none' : paint}
      fill-rule="evenodd"
      stroke={line ? css(line.color, look.theme) : 'none'}
      stroke-width={line?.width}
      stroke-dasharray={line && DASHES[line.dash]?.map((d) => d * Math.max(line.width, 0.75)).join(' ')}
      stroke-linejoin="round"
      marker-start={shape.open && line?.head ? `url(#${id}-arrow)` : undefined}
      marker-end={shape.open && line?.tail ? `url(#${id}-arrow)` : undefined}
    />
  {/each}
</svg>

<style>
  svg {
    position: absolute;
    inset: 0;
    overflow: visible;
  }
</style>
