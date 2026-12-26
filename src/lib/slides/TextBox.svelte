<script lang="ts">
  import type { Snippet } from 'svelte';
  import { textArea } from './shapes';
  import { levelOf, renderText } from './text';
  import type { Look, Obj } from './types';

  /** Places text inside an object. `editor` replaces the text while it is edited. */
  let { object, look, editor }: { object: Obj; look: Look; editor?: Snippet<[Obj]> } = $props();
  const body = $derived(object.text!);
  const frame = $derived.by(() => {
    const [l, t, r, b] = textArea(object);
    const box = {
      x: object.w * l,
      y: object.h * t,
      w: object.w * (1 - l - r),
      h: object.h * (1 - t - b),
    };
    if (!body.turn) return { ...box, turn: 0 };
    // Turned text is laid out lying down, then turned about the middle.
    return {
      x: box.x + (box.w - box.h) / 2,
      y: box.y + (box.h - box.w) / 2,
      w: box.h,
      h: box.w,
      turn: body.turn,
    };
  });
  const insets = $derived.by(() => {
    const [l, t, r, b] = body.insets;
    if (body.turn === 90) return [r, b, l, t];
    return body.turn === 270 ? [l, t, r, b] : [t, r, b, l];
  });
  const place = { top: 'flex-start', middle: 'center', bottom: 'flex-end' };
  const align = $derived(
    body.paragraphs[0]?.align ??
      levelOf(look.styles[object.style], body.paragraphs[0]?.level ?? 0).para.align,
  );
</script>

<div
  class="frame"
  style:left="{frame.x}px"
  style:top="{frame.y}px"
  style:width="{frame.w}px"
  style:height="{frame.h}px"
  style:padding={insets.map((i) => `${i}px`).join(' ')}
  style:justify-content={place[body.anchor]}
  style:transform={frame.turn || object.flipV ? `rotate(${frame.turn + (object.flipV ? 180 : 0)}deg)` : null}
>
  <div
    class={['holder', { free: !body.wrap }]}
    style:align-self={body.wrap
      ? 'stretch'
      : align === 'center'
        ? 'center'
        : align === 'right'
          ? 'flex-end'
          : 'flex-start'}
    style:--scale={body.scale}
    style:--tight={1 - body.tighten}
  >
    {#if editor}
      {@render editor(object)}
    {:else}
      <div
        class="slide-text"
        {@attach (element) =>
          element.replaceChildren(...renderText(body, look.styles[object.style] ?? [], look))}
      ></div>
    {/if}
  </div>
</div>

<style>
  .frame {
    position: absolute;
    display: flex;
    box-sizing: border-box;
    flex-direction: column;
  }
  .holder {
    flex: none;
    min-width: 0;
  }
  .holder :global(.slide-text) {
    --s: var(--scale);
    --t: var(--tight);
  }
  .free :global(.slide-text) {
    white-space: pre;
  }
</style>
