<script lang="ts" module>
  const BASE = [
    '#000000',
    '#44546a',
    '#4472c4',
    '#ed7d31',
    '#a5a5a5',
    '#ffc000',
    '#5b9bd5',
    '#70ad47',
    '#c00000',
    '#7030a0',
  ];
  const mix = (hex: string, target: number, amount: number) =>
    '#' +
    [1, 3, 5]
      .map((i) => {
        const v = parseInt(hex.slice(i, i + 2), 16);
        return Math.round(v + (target - v) * amount)
          .toString(16)
          .padStart(2, '0');
      })
      .join('');
  export const PALETTE: string[][] = [
    [
      '#ffffff',
      '#f2f2f2',
      '#d9d9d9',
      '#bfbfbf',
      '#a6a6a6',
      '#7f7f7f',
      '#595959',
      '#404040',
      '#262626',
      '#000000',
    ],
    ...[0.8, 0.6, 0.4].map((a) => BASE.map((c) => mix(c, 255, a))),
    BASE,
    BASE.map((c) => mix(c, 0, 0.4)),
    [
      '#ff0000',
      '#ff9900',
      '#ffff00',
      '#00ff00',
      '#00ffff',
      '#0000ff',
      '#9900ff',
      '#ff00ff',
      '#ff6699',
      '#996633',
    ],
  ];
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    value: string | null;
    /** Label of the choice that removes the colour. */
    noneLabel: string;
    onpick: (color: string | null) => void;
    /** Colours that follow the theme of the document. */
    theme?: { value: string; css: string; label: string }[][];
    /** More choices, below the colours. */
    children?: Snippet;
  }
  let { value, noneLabel, onpick, theme, children }: Props = $props();
  let custom = $state('');
  const valid = $derived(/^#?[0-9a-f]{6}$/i.test(custom.trim()));
  const apply = () => valid && onpick('#' + custom.trim().replace('#', '').toLowerCase());
</script>

<div class="panel">
  <button type="button" class="none" onclick={() => onpick(null)}>{noneLabel}</button>
  {#if theme}
    <div class="grid theme" role="group" aria-label="Theme colours">
      {#each theme.flat() as swatch (swatch.value)}
        <button
          type="button"
          class={['swatch', { current: swatch.value === value }]}
          style:background={swatch.css}
          aria-label={swatch.label}
          data-tip={swatch.label}
          onclick={() => onpick(swatch.value)}
        ></button>
      {/each}
    </div>
  {/if}
  <div class="grid">
    {#each PALETTE as row, r (r)}
      {#each row as color, c (`${r}-${c}`)}
        <button
          type="button"
          class={['swatch', { current: color === value }]}
          style:background={color}
          aria-label={color}
          data-tip={color}
          onclick={() => onpick(color)}
        ></button>
      {/each}
    {/each}
  </div>
  <form
    onsubmit={(e) => {
      e.preventDefault();
      apply();
    }}
  >
    <span class="sample" style:background={valid ? '#' + custom.trim().replace('#', '') : 'transparent'}
    ></span>
    <input aria-label="Custom colour, as hex" placeholder="#336699" maxlength="7" bind:value={custom} />
    <button type="submit" disabled={!valid}>Use</button>
  </form>
  {@render children?.()}
</div>

<style>
  .panel {
    padding: 4px;
  }
  .none,
  form button {
    height: 28px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: none;
  }
  .none {
    width: 100%;
    margin-bottom: 8px;
  }
  .none:hover,
  form button:hover {
    background: var(--hover);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(10, 20px);
    gap: 3px;
  }
  .theme {
    margin-bottom: 8px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--border);
  }
  .swatch {
    width: 20px;
    height: 20px;
    padding: 0;
    border: 1px solid rgb(128 128 128 / 35%);
    border-radius: 3px;
  }
  .swatch:hover,
  .current {
    outline: 2px solid var(--focus);
    outline-offset: 0;
  }
  form {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 10px;
  }
  .sample {
    width: 22px;
    height: 22px;
    border: 1px solid var(--border-strong);
    border-radius: 3px;
  }
  input {
    flex: 1;
    min-width: 0;
    height: 28px;
    padding: 0 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
  }
  form button {
    padding: 0 10px;
  }
  form button:disabled {
    opacity: 0.4;
  }
</style>
