<script lang="ts">
  import { app, canEdit } from '$lib/app.svelte';
  import { TEMPLATES } from '$lib/templates';
  import type { Kind } from '$lib/types';
  import { KIND_COLOR, KIND_ICON } from './kinds';

  let { kind, limit }: { kind?: Kind; limit?: number } = $props();
  const shown = $derived(
    TEMPLATES.filter((t) => canEdit(t.kind) && (!kind || t.kind === kind)).slice(0, limit),
  );
</script>

<div class="grid">
  {#each shown as template (template.id)}
    {const Icon = $derived(KIND_ICON[template.kind])}
    <button
      type="button"
      data-template={template.id}
      onclick={() => void app.create(template.kind, template.id)}
    >
      <span class="icon" style:color={KIND_COLOR[template.kind]}><Icon size={22} strokeWidth={1.5} /></span>
      <span class="text">
        <span class="name">{template.name}</span><span class="about">{template.description}</span>
      </span>
    </button>
  {/each}
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 10px;
  }
  button {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 13px 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    text-align: left;
    transition: border-color var(--speed);
  }
  button:hover {
    border-color: var(--border-strong);
    background: var(--surface-2);
  }
  .icon {
    display: flex;
    margin-top: 1px;
  }
  .text {
    display: flex;
    flex-direction: column;
  }
  .name {
    font-weight: 600;
  }
  .about {
    font-size: var(--text-sm);
    color: var(--text-3);
  }
</style>
