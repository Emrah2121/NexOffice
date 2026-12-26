<script lang="ts">
  import SlideView from './SlideView.svelte';
  import type { Deck, Slide } from './types';

  interface Props {
    deck: Omit<Deck, 'slides'>;
    /** The slides to print, and all slides, for their numbers. */
    slides: Slide[];
    all: Slide[];
    doc: string;
  }
  let { deck, slides, all, doc }: Props = $props();
</script>

<svelte:element this={'style'}>{`@page{size:${deck.width}pt ${deck.height}pt;margin:0}`}</svelte:element>
{#each slides as slide (slide.key)}
  <!-- A hair less than the page, so that rounding never adds an empty one. -->
  <div class="page" style:width="{deck.width}pt" style:height="{deck.height - 0.1}pt">
    <div class="scale">
      <SlideView {deck} {slide} number={all.indexOf(slide) + 1} {doc} />
    </div>
  </div>
{/each}

<style>
  .page {
    position: relative;
    overflow: hidden;
    break-after: page;
  }
  .page:last-child {
    break-after: auto;
  }
  .scale {
    width: max-content;
    transform: scale(1.33333);
    transform-origin: 0 0;
  }
</style>
