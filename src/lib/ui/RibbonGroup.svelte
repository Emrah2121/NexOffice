<script lang="ts">
  import type { Snippet } from 'svelte';

  /** With `rows`, children flow into two short rows. */
  let { label, rows = false, children }: { label: string; rows?: boolean; children: Snippet } = $props();
</script>

<div class={['group', { rows }]} role="group" aria-label={label}>{@render children()}</div>

<style>
  .group {
    display: flex;
    flex: none;
    align-items: center;
    gap: 2px;
    padding: 0 8px;
    border-right: 1px solid var(--border);
  }
  .group:last-child {
    border-right: 0;
  }
  .rows {
    flex-direction: column;
    align-items: flex-start;
    justify-content: center;
    gap: 4px;
  }
  .rows > :global(.row) {
    display: flex;
    align-items: center;
    gap: 2px;
  }
</style>
