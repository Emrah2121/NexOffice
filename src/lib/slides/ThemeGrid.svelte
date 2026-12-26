<script lang="ts">
  import type { SlidesEditor } from './editor.svelte';
  import { THEMES } from './themes';

  let { editor, onpick }: { editor: SlidesEditor; onpick: () => void } = $props();
</script>

<div class="grid">
  {#each THEMES as theme (theme.name)}
    <button
      type="button"
      aria-label="{theme.name} theme"
      aria-pressed={editor.theme.name === theme.name}
      style:background={theme.colors.lt1}
      style:color={theme.colors.dk1}
      onclick={() => (onpick(), editor.setTheme(theme))}
    >
      <span class="sample" style:font-family={`"${theme.major}"`}>Aa</span>
      <span class="colors">
        {#each [1, 2, 3, 4, 5, 6] as n (n)}
          <span style:background={theme.colors[`accent${n}`]}></span>
        {/each}
      </span>
      <span class="name">{theme.name}</span>
    </button>
  {/each}
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(4, 104px);
    gap: 8px;
    padding: 4px;
  }
  button {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 8px 10px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    text-align: left;
  }
  button:hover,
  [aria-pressed='true'] {
    outline: 2px solid var(--slides);
  }
  .sample {
    font-size: 20px;
    line-height: 1.2;
  }
  .colors {
    display: flex;
    gap: 2px;
  }
  .colors span {
    flex: 1;
    height: 8px;
    border-radius: 1px;
  }
  .name {
    font-size: var(--text-xs);
  }
</style>
