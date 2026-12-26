<script lang="ts">
  import { mediaUrl } from '$lib/ipc';
  import { backgroundCss } from './color';
  import type { SlidesEditor } from './editor.svelte';

  let { editor, onpick }: { editor: SlidesEditor; onpick: (index: number) => void } = $props();
  const WIDTH = 116;
  // The layouts of an open presentation never change.
  // svelte-ignore state_referenced_locally
  const { width, height, layouts } = editor.deck;
  const scale = WIDTH / width;
</script>

<div class="grid">
  {#each layouts as layout, i (i)}
    <button type="button" aria-label={layout.name} onclick={() => onpick(i)}>
      <span
        class="page"
        style="width:{WIDTH}px;height:{height * scale}px;{backgroundCss(
          layout.background,
          editor.themes[layout.theme],
          (m) => mediaUrl(editor.doc, m),
        )}"
      >
        {#each layout.placeholders as p (p.id)}
          <span
            class={['box', { title: /title/i.test(p.placeholder?.kind ?? '') }]}
            style="left:{p.x * scale}px;top:{p.y * scale}px;width:{p.w * scale}px;height:{p.h * scale}px"
          ></span>
        {/each}
      </span>
      <span class="name">{layout.name}</span>
    </button>
  {/each}
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(3, auto);
    gap: 4px;
  }
  button {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    padding: 7px;
    border: 0;
    border-radius: var(--radius-md);
    background: none;
  }
  button:hover {
    background: var(--hover);
  }
  .page {
    position: relative;
    overflow: hidden;
    box-shadow: 0 0 0 1px var(--border-strong);
  }
  .box {
    position: absolute;
    border: 1px solid rgb(110 122 145 / 80%);
    background: rgb(140 152 175 / 22%);
  }
  .title {
    background: rgb(120 134 160 / 50%);
  }
  .name {
    max-width: 116px;
    overflow: hidden;
    font-size: var(--text-xs);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
