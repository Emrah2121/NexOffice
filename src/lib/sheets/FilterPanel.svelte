<script lang="ts">
  import { onMount } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { ipc } from '$lib/ipc';
  import Button from '$lib/ui/Button.svelte';
  import Popover from '$lib/ui/Popover.svelte';
  import type { SheetEditor } from './editor.svelte';

  interface Props {
    editor: SheetEditor;
    col: number;
    anchor: HTMLElement | undefined;
    onclose: () => void;
  }
  let { editor, col, anchor, onclose }: Props = $props();
  const LIMIT = 1000;
  let values = $state.raw<string[]>([]);
  const on = new SvelteSet<string>();
  let query = $state('');
  let ready = $state(false);
  const shown = $derived(values.filter((v) => v.toLowerCase().includes(query.trim().toLowerCase())));
  const every = $derived(shown.length > 0 && shown.every((v) => on.has(v)));

  onMount(async () => {
    try {
      const list = await ipc.sheetFilterValues(editor.tab.id, editor.index, col);
      values = list.map(([text]) => text);
      for (const [text, visible] of list) if (visible) on.add(text);
      ready = true;
    } catch (error) {
      editor.fail(error);
      onclose();
    }
  });

  function apply(visible: string[] | null) {
    void editor.apply({ do: 'filterColumn', sheet: editor.index, col, visible });
    onclose();
  }
  function submit() {
    // With a search, only the ticked results stay.
    const chosen = (query.trim() ? shown : values).filter((v) => on.has(v));
    apply(chosen.length === values.length ? null : chosen);
  }
  function sort(descending: boolean) {
    const area = editor.sheet.filter?.area;
    if (area) {
      void editor.apply({ do: 'sort', sheet: editor.index, area, keys: [{ col, descending }], header: true });
    }
    onclose();
  }
</script>

<Popover {anchor} {onclose} label="Filter">
  <form
    class="panel"
    onsubmit={(e) => {
      e.preventDefault();
      submit();
    }}
  >
    <div class="sorts">
      <Button onclick={() => sort(false)}>Smallest first</Button>
      <Button onclick={() => sort(true)}>Largest first</Button>
    </div>
    <input class="search" aria-label="Search values" placeholder="Search values" bind:value={query} />
    <div class="list" role="group" aria-label="Values to show">
      <label>
        <input
          type="checkbox"
          checked={every}
          onchange={() => {
            const add = !every;
            for (const v of shown)
              if (add) on.add(v);
              else on.delete(v);
          }}
        />
        <em>All{query ? ' found' : ''}</em>
      </label>
      {#each shown.slice(0, LIMIT) as value (value)}
        <label>
          <input
            type="checkbox"
            checked={on.has(value)}
            onchange={() => (on.has(value) ? on.delete(value) : on.add(value))}
          />
          <span>{value || '(empty)'}</span>
        </label>
      {/each}
      {#if shown.length > LIMIT}<p>{shown.length - LIMIT} more. Search to find them.</p>{/if}
      {#if ready && !shown.length}<p>No values found</p>{/if}
    </div>
    <div class="foot">
      <Button onclick={() => apply(null)}>Show all</Button>
      <Button tone="primary" type="submit" disabled={!ready || !shown.some((v) => on.has(v))}>Apply</Button>
    </div>
  </form>
</Popover>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: 244px;
    padding: 4px;
  }
  .sorts,
  .foot {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
  .search {
    height: 28px;
    padding: 0 8px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--surface);
  }
  .list {
    height: 190px;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 4px;
  }
  label {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 2px 5px;
    border-radius: 3px;
    content-visibility: auto;
    contain-intrinsic-height: 23px;
  }
  label:hover {
    background: var(--hover);
  }
  span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  em {
    font-style: normal;
    font-weight: 600;
  }
  p {
    padding: 6px;
    color: var(--text-3);
    font-size: var(--text-sm);
  }
</style>
