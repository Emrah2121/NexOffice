<script lang="ts">
  import type { Snippet } from 'svelte';

  let { label, hint, children }: { label: string; hint?: string; children: Snippet } = $props();
</script>

<label class="field">
  <span class="name">{label}</span>
  {@render children()}
  {#if hint}<span class="hint">{hint}</span>{/if}
</label>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-bottom: 12px;
  }
  .name {
    font-size: var(--text-sm);
    font-weight: 500;
    color: var(--text-2);
  }
  .hint {
    font-size: var(--text-xs);
    color: var(--text-3);
  }
  .field :global(:is(input:not([type='checkbox']), select, textarea)) {
    width: 100%;
    height: 32px;
    padding: 0 10px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--surface);
  }
  .field :global(textarea) {
    height: auto;
    padding: 8px 10px;
    resize: vertical;
  }
</style>
