<script lang="ts">
  import { GALLERY, outlines } from './shapes';

  let { onpick }: { onpick: (shape: string) => void } = $props();
  const path = (shape: string) => {
    if (shape === 'line') return 'M2,18L22,6';
    if (shape === 'arrow') return 'M2,18L22,6M15,6L22,6L20,13';
    if (shape === 'doubleArrow') return 'M2,18L22,6M15,6L22,6L20,13M9,18L2,18L4,11';
    return outlines({ shape, w: 22, h: 17 })
      .map((o) => o.d)
      .join('');
  };
</script>

{#each GALLERY as group (group.label)}
  <h3>{group.label}</h3>
  <div class="grid">
    {#each group.shapes as [shape, name] (shape)}
      <button type="button" aria-label={name} data-tip={name} onclick={() => onpick(shape)}>
        <svg width="28" height="24" viewBox="-2 -3 28 24" aria-hidden="true">
          <path d={path(shape)} fill="none" stroke="currentColor" stroke-width="1.4" fill-rule="evenodd" />
        </svg>
      </button>
    {/each}
  </div>
{/each}

<style>
  h3 {
    padding: 6px 6px 2px;
    color: var(--text-3);
    font-size: var(--text-xs);
    font-weight: 600;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(7, 34px);
  }
  button {
    display: grid;
    place-items: center;
    height: 32px;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
  }
  button:hover {
    background: var(--hover);
  }
</style>
