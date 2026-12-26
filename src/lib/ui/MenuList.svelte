<script lang="ts">
  import Check from '@lucide/svelte/icons/check';
  import { onMount } from 'svelte';
  import type { MenuEntry, MenuItem } from '$lib/feedback.svelte';

  let {
    items,
    onclose,
    label = 'Menu',
  }: { items: MenuEntry[]; onclose: () => void; label?: string } = $props();
  let list: HTMLDivElement;
  const checkable = $derived(items.some((i) => i !== 'separator' && i.checked !== undefined));

  onMount(() => focusItem(0));

  function focusItem(step: number) {
    const all = [...list.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')];
    if (!all.length) return;
    const at = all.indexOf(document.activeElement as HTMLButtonElement);
    all[step === 0 ? 0 : (at + step + all.length) % all.length].focus();
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'ArrowDown') focusItem(1);
    else if (event.key === 'ArrowUp') focusItem(-1);
    else return;
    event.preventDefault();
  }

  function choose(item: MenuItem) {
    onclose();
    item.run();
  }
</script>

<div bind:this={list} class="menu" role="menu" aria-label={label} tabindex="-1" {onkeydown}>
  {#each items as item, index (index)}
    {#if item === 'separator'}
      <hr />
    {:else}
      <button
        class={{ danger: item.danger }}
        type="button"
        role={item.checked === undefined ? 'menuitem' : 'menuitemcheckbox'}
        aria-checked={item.checked}
        disabled={item.disabled}
        onclick={() => choose(item)}
      >
        <span class="mark">
          {#if item.checked}<Check size={14} />{:else if item.icon}<item.icon size={15} />{/if}
        </span>
        <span class={['label', { tight: !checkable && !item.icon }]}>{item.label}</span>
        {#if item.shortcut}<kbd>{item.shortcut}</kbd>{/if}
      </button>
    {/if}
  {/each}
</div>

<style>
  .menu {
    min-width: 180px;
    outline: none;
  }
  button {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 28px;
    padding: 3px 10px 3px 6px;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    text-align: left;
  }
  button:hover,
  button:focus-visible {
    background: var(--hover);
  }
  button:disabled {
    opacity: 0.4;
  }
  .danger {
    color: var(--danger);
  }
  .mark {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    color: var(--text-2);
  }
  .label {
    flex: 1;
    white-space: nowrap;
  }
  kbd {
    margin-left: 20px;
    font: inherit;
    font-size: var(--text-xs);
    color: var(--text-3);
  }
  hr {
    margin: 5px 4px;
    border: 0;
    border-top: 1px solid var(--border);
  }
</style>
