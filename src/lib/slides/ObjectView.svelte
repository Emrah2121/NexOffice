<script lang="ts">
  import type { Snippet } from 'svelte';
  import { mediaUrl } from '$lib/ipc';
  import Self from './ObjectView.svelte';
  import Outline from './Outline.svelte';
  import { outlines } from './shapes';
  import { hasText } from './text';
  import TextBox from './TextBox.svelte';
  import type { Look, Obj } from './types';

  interface Props {
    object: Obj;
    look: Look;
    /** Objects of the slide itself can be picked. Parts of groups and layouts cannot. */
    pickable?: boolean;
    editor?: Snippet<[Obj]>;
  }
  let { object, look, pickable = false, editor }: Props = $props();
  const crop = $derived.by(() => {
    const [l, t, r, b] = object.crop ?? [0, 0, 0, 0];
    const [w, h] = [1 / (1 - l - r), 1 / (1 - t - b)];
    return `left:${-l * w * 100}%;top:${-t * h * 100}%;width:${w * 100}%;height:${h * 100}%`;
  });
  const flip = $derived(
    object.flipH || object.flipV ? `scale(${object.flipH ? -1 : 1},${object.flipV ? -1 : 1})` : undefined,
  );
  const inner = $derived(object.inner ?? [object.w, object.h]);
</script>

<div
  class="object"
  data-object={pickable ? object.id : undefined}
  style:left="{object.x}px"
  style:top="{object.y}px"
  style:width="{object.w}px"
  style:height="{object.h}px"
  style:transform={object.rotation ? `rotate(${object.rotation}deg)` : null}
>
  {#if object.kind === 'opaque'}
    {#if object.children?.length}
      <div
        class="inner"
        style:width="{inner[0]}px"
        style:height="{inner[1]}px"
        style:transform="{flip ? `${flip} ` : ''}scale({object.w / (inner[0] || 1)},{object.h /
          (inner[1] || 1)})"
        style:transform-origin={flip ? 'center' : '0 0'}
      >
        {#each object.children as child, i (i)}<Self object={child} {look} />{/each}
      </div>
    {:else}
      <div class="opaque">{object.label}</div>
    {/if}
  {:else if object.kind === 'image' && object.media}
    <div
      class="picture"
      style:transform={flip}
      style:clip-path={object.shape === 'rect'
        ? 'inset(0)'
        : `path("${outlines(object)
            .map((o) => o.d)
            .join('')}")`}
    >
      <img src={mediaUrl(look.doc, object.media)} alt={object.alt ?? ''} style={crop} draggable="false" />
    </div>
    {#if object.line}<Outline {object} {look} />{/if}
  {:else}
    <Outline {object} {look} />
  {/if}
  {#if object.text && (editor || hasText(object.text))}<TextBox {object} {look} {editor} />{/if}
</div>

<style>
  .object {
    position: absolute;
  }
  .inner {
    position: absolute;
    top: 0;
    left: 0;
  }
  .picture {
    position: absolute;
    inset: 0;
  }
  img {
    position: absolute;
    display: block;
    max-width: none;
  }
  .opaque {
    display: grid;
    position: absolute;
    inset: 0;
    place-items: center;
    overflow: hidden;
    border: 1px dashed #7b879b;
    background: rgb(233 237 244 / 85%);
    color: #3c4657;
    font:
      14px 'Segoe UI',
      sans-serif;
  }
</style>
