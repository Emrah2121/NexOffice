<script lang="ts">
  import type { Snippet } from 'svelte';
  import { mediaUrl } from '$lib/ipc';
  import '../../styles/slide.css';
  import { backgroundCss } from './color';
  import ObjectView from './ObjectView.svelte';
  import type { Deck, Look, Obj, Slide } from './types';

  /** Draws a slide at one CSS pixel per point. Everything that shows slides scales this. */
  interface Props {
    deck: Pick<Deck, 'width' | 'height' | 'themes' | 'styles' | 'layouts'>;
    slide: Slide;
    number: number;
    doc: string;
    editing?: number | null;
    editor?: Snippet<[Obj]>;
    pickable?: boolean;
  }
  let { deck, slide, number, doc, editing = null, editor, pickable = false }: Props = $props();
  const layout = $derived(deck.layouts[slide.layout]);
  const look = $derived<Look>({ doc, theme: deck.themes[layout.theme], styles: deck.styles, number });
  const background = $derived(
    backgroundCss(slide.background ?? layout.background, look.theme, (m) => mediaUrl(doc, m)),
  );
</script>

<div class="slide" style="width:{deck.width}px;height:{deck.height}px;{background}">
  {#if slide.fixed}
    {#each layout.fixed as object, i (i)}<ObjectView {object} {look} />{/each}
  {/if}
  {#each slide.objects as object (object.id)}
    <ObjectView {object} {look} {pickable} editor={editing === object.id ? editor : undefined} />
  {/each}
</div>

<style>
  .slide {
    position: relative;
    overflow: hidden;
    print-color-adjust: exact;
  }
</style>
