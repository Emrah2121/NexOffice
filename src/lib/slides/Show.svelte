<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount } from 'svelte';
  import { app } from '$lib/app.svelte';
  import { ipc } from '$lib/ipc';
  import type { SlidesEditor } from './editor.svelte';
  import SlideView from './SlideView.svelte';

  let { editor }: { editor: SlidesEditor } = $props();
  let stage: HTMLDivElement;
  let width = $state(innerWidth);
  let height = $state(innerHeight);
  let blank = $state<'black' | 'white' | null>(null);
  let over = $state(false);
  let idle = $state(false);
  let typed = '';
  let timer: ReturnType<typeof setTimeout> | undefined;

  const slides = $derived(editor.slides);
  const view = $derived(editor.view);
  const index = $derived(editor.showing ?? 0);
  const scale = $derived(Math.min(width / view.width, height / view.height));

  function step(by: 1 | -1) {
    blank = null;
    if (over) {
      if (by > 0) leave();
      else over = false;
      return;
    }
    let next = index + by;
    while (slides[next]?.hidden) next += by;
    if (slides[next]) editor.showing = next;
    else if (by > 0) over = true;
  }

  function jump(to: number) {
    over = false;
    blank = null;
    if (slides[to]) editor.showing = to;
  }

  function leave() {
    editor.go(index);
    editor.showing = null;
  }

  function wake() {
    idle = false;
    clearTimeout(timer);
    timer = setTimeout(() => (idle = true), 2500);
  }

  function onkeydown(event: KeyboardEvent) {
    // Nothing behind the show may react.
    event.preventDefault();
    event.stopPropagation();
    const { key } = event;
    if (/^\d$/.test(key)) {
      typed += key;
      return;
    }
    const number = Number(typed);
    typed = '';
    if (key === 'Escape') leave();
    else if (key === 'Enter' && number) jump(number - 1);
    else if ([' ', 'Enter', 'ArrowRight', 'ArrowDown', 'PageDown', 'n', 'N'].includes(key)) step(1);
    else if (['Backspace', 'ArrowLeft', 'ArrowUp', 'PageUp', 'p', 'P'].includes(key)) step(-1);
    else if (key === 'Home') jump(slides.findIndex((s) => !s.hidden));
    else if (key === 'End') jump(slides.findLastIndex((s) => !s.hidden));
    else if (key === 'b' || key === 'B' || key === '.') blank = blank ? null : 'black';
    else if (key === 'w' || key === 'W' || key === ',') blank = blank ? null : 'white';
  }

  function onclick(event: MouseEvent) {
    const link = (event.target as Element).closest('a');
    event.preventDefault();
    if (link) ipc.openLink(link.getAttribute('href') ?? '').catch((e) => app.fail(e));
    else step(1);
  }

  onMount(() => {
    // The top layer covers the title bar and everything else.
    stage.showPopover?.();
    stage.focus();
    wake();
    const window_ = getCurrentWindow();
    window_.setFullscreen(true).catch((e) => app.fail(e));
    window.addEventListener('keydown', onkeydown, true);
    return () => {
      clearTimeout(timer);
      window.removeEventListener('keydown', onkeydown, true);
      window_.setFullscreen(false).catch((e) => app.fail(e));
    };
  });
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} />

<!-- Keys are handled for the whole window while the show runs. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<div
  bind:this={stage}
  class={['show', blank, { idle }]}
  popover="manual"
  role="document"
  aria-label="Slide show, slide {index + 1} of {slides.length}"
  tabindex="-1"
  {onclick}
  onpointermove={wake}
  oncontextmenu={(e) => {
    e.preventDefault();
    step(-1);
  }}
>
  {#if over}
    <p class="end">End of the slide show. Click to leave.</p>
  {:else if !blank}
    <div class="fit" style:width="{view.width * scale}px" style:height="{view.height * scale}px">
      {#key slides[index].key}
        <div class="scale" style:transform="scale({scale})">
          <SlideView deck={view} slide={slides[index]} number={index + 1} doc={editor.doc} />
        </div>
      {/key}
    </div>
  {/if}
</div>

<style>
  .show {
    position: fixed;
    inset: 0;
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    max-width: none;
    max-height: none;
    margin: 0;
    padding: 0;
    overflow: hidden;
    border: 0;
    background: #000;
    outline: none;
  }
  .white {
    background: #fff;
  }
  .idle {
    cursor: none;
  }
  .fit {
    position: relative;
    overflow: hidden;
  }
  .scale {
    width: max-content;
    transform-origin: 0 0;
  }
  .end {
    color: #aeb6c4;
    font-size: 18px;
  }
</style>
