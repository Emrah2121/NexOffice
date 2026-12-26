<script lang="ts">
  import type { PdfEditor } from './editor.svelte';

  let { editor }: { editor: PdfEditor } = $props();
  const WIDTH = 124;
  let list: HTMLDivElement;
  let top = $state(0);
  let room = $state(600);
  let ratio = $state(1.414);

  // Every place has the shape of the first page. Other pages are fitted inside it.
  $effect(() => {
    const { doc, rotation } = editor;
    void doc?.getPage(1).then((page) => {
      const { width, height } = page.getViewport({ scale: 1, rotation: (page.rotate + rotation) % 360 });
      ratio = Math.min(1.8, Math.max(0.5, height / width));
    });
  });
  const height = $derived(Math.round(WIDTH * ratio));
  const step = $derived(height + 30);
  const first = $derived(Math.max(0, Math.floor((top - room / 2) / step)));
  const last = $derived(Math.min(editor.count, Math.ceil((top + room * 1.5) / step)));
  const shown = $derived(Array.from({ length: Math.max(0, last - first) }, (_, i) => first + i + 1));

  $effect(() => {
    const at = (editor.page - 1) * step;
    if (at < list.scrollTop) list.scrollTop = at;
    else if (at + step + 10 > list.scrollTop + list.clientHeight)
      list.scrollTop = at + step + 10 - list.clientHeight;
  });

  const draw = (page: number) => (canvas: HTMLCanvasElement) => {
    // Turning the pages draws them anew.
    void editor.rotation;
    return editor.thumb(page, canvas, WIDTH, height);
  };
  function onkeydown(event: KeyboardEvent) {
    const next = {
      ArrowDown: editor.page + 1,
      ArrowUp: editor.page - 1,
      Home: 1,
      End: editor.count,
    }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    editor.go(next);
  }
</script>

<div
  class="thumbs"
  bind:this={list}
  bind:clientHeight={room}
  onscroll={(e) => (top = e.currentTarget.scrollTop)}
  role="listbox"
  aria-label="Pages"
  tabindex="0"
  aria-activedescendant="page-{editor.tab.id}-{editor.page}"
  {onkeydown}
>
  <div class="all" style:height="{editor.count * step + 10}px">
    {#each shown as page (page)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div
        class="page"
        id="page-{editor.tab.id}-{page}"
        role="option"
        aria-selected={editor.page === page}
        aria-label="Page {page}"
        tabindex="-1"
        style:top="{(page - 1) * step + 10}px"
        onclick={() => editor.go(page)}
      >
        <span class="sheet" style="width:{WIDTH}px;height:{height}px">
          <canvas {@attach draw(page)}></canvas>
        </span>
        <span>{page}</span>
      </div>
    {/each}
  </div>
</div>

<style>
  .thumbs {
    height: 100%;
    overflow: auto;
  }
  .all {
    position: relative;
  }
  .page {
    position: absolute;
    right: 0;
    left: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    color: var(--text-3);
    font-size: var(--text-xs);
  }
  .sheet {
    display: grid;
    place-items: center;
  }
  canvas {
    max-width: 100%;
    max-height: 100%;
    border-radius: 2px;
    background: #fff;
    box-shadow: 0 0 0 1px var(--border-strong);
  }
  [aria-selected='true'] {
    color: var(--pdf);
    font-weight: 600;
  }
  [aria-selected='true'] canvas {
    box-shadow: 0 0 0 2px var(--pdf);
  }
</style>
