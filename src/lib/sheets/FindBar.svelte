<script lang="ts">
  import ArrowDown from '@lucide/svelte/icons/arrow-down';
  import ArrowUp from '@lucide/svelte/icons/arrow-up';
  import CaseSensitive from '@lucide/svelte/icons/case-sensitive';
  import SquareEqual from '@lucide/svelte/icons/square-equal';
  import X from '@lucide/svelte/icons/x';
  import { onMount } from 'svelte';
  import { feedback } from '$lib/feedback.svelte';
  import { ipc } from '$lib/ipc';
  import Button from '$lib/ui/Button.svelte';
  import RibbonButton from '$lib/ui/RibbonButton.svelte';
  import type { SheetEditor } from './editor.svelte';

  let { editor }: { editor: SheetEditor } = $props();
  let field: HTMLInputElement;
  let text = $state('');
  let replacement = $state('');
  let matchCase = $state(false);
  let whole = $state(false);
  let found = $state.raw<[row: number, col: number][]>([]);
  let current = $state(0);
  let turn = 0;

  onMount(() => {
    field.focus();
  });

  async function search(jump = true) {
    const mine = ++turn;
    try {
      await editor.settled();
      const list = text ? await ipc.sheetFind(editor.tab.id, editor.index, text, matchCase, whole) : [];
      if (mine !== turn) return;
      found = list;
      const { row, col } = editor.selection;
      const at = list.findIndex(([r, c]) => r > row || (r === row && c >= col));
      current = Math.max(0, at);
      if (jump) show();
    } catch (error) {
      editor.fail(error);
    }
  }
  $effect(() => {
    void editor.index;
    void search(false);
  });
  function show() {
    const at = found[current];
    if (at) editor.goTo(at[0], at[1]);
  }
  function step(by: number) {
    if (!found.length) return;
    current = (current + by + found.length) % found.length;
    show();
  }
  async function replaceOne() {
    const at = found[current];
    if (!at) return;
    const [row, col] = at;
    try {
      const { detail } = await ipc.sheetDetail(editor.tab.id, editor.index, row, col, []);
      const pattern = text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
      const next = detail.input.replace(new RegExp(pattern, matchCase ? 'g' : 'gi'), () => replacement);
      if (next === detail.input) {
        // The match is only in how the value is shown, such as a thousands separator.
        step(1);
        return;
      }
      await editor.apply({ do: 'input', sheet: editor.index, cells: [{ row, col, text: next }] });
      const before = current;
      await search(false);
      current = Math.min(before, Math.max(0, found.length - 1));
      show();
    } catch (error) {
      editor.fail(error);
    }
  }
  async function replaceAll() {
    const done = await editor.apply({
      do: 'replace',
      sheet: editor.index,
      find: text,
      with: replacement,
      matchCase,
      whole,
    });
    if (!done) return;
    feedback.toast(done.count === 1 ? 'Changed 1 cell' : `Changed ${done.count ?? 0} cells`, 'success');
    await search(false);
  }
  function close() {
    editor.findOpen = false;
    editor.focusGrid();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="find"
  role="search"
  aria-label="Find and replace"
  onkeydown={(e) => {
    if (e.key !== 'Escape') return;
    e.stopPropagation();
    close();
  }}
>
  <div class="row">
    <input
      bind:this={field}
      bind:value={text}
      aria-label="Find"
      placeholder="Find in this sheet"
      spellcheck="false"
      oninput={() => void search()}
      onkeydown={(e) => {
        if (e.key !== 'Enter') return;
        e.preventDefault();
        step(e.shiftKey ? -1 : 1);
      }}
    />
    <span class="count" aria-live="polite">
      {text ? (found.length ? `${current + 1} of ${found.length}` : 'No matches') : ''}
    </span>
    <RibbonButton
      icon={CaseSensitive}
      label="Match case"
      active={matchCase}
      onclick={() => ((matchCase = !matchCase), void search())}
    />
    <RibbonButton
      icon={SquareEqual}
      label="Whole cell"
      active={whole}
      onclick={() => ((whole = !whole), void search())}
    />
    <RibbonButton icon={ArrowUp} label="Previous match" disabled={!found.length} onclick={() => step(-1)} />
    <RibbonButton icon={ArrowDown} label="Next match" disabled={!found.length} onclick={() => step(1)} />
    <RibbonButton icon={X} label="Close" onclick={close} />
  </div>
  {#if editor.replaceOpen}
    <div class="row">
      <input
        bind:value={replacement}
        aria-label="Replace with"
        placeholder="Replace with"
        spellcheck="false"
        onkeydown={(e) => {
          if (e.key !== 'Enter') return;
          e.preventDefault();
          void replaceOne();
        }}
      />
      <Button onclick={replaceOne} disabled={!found.length}>Replace</Button>
      <Button onclick={replaceAll} disabled={!found.length}>Replace all</Button>
    </div>
  {/if}
</div>

<style>
  .find {
    position: absolute;
    top: 34px;
    right: 28px;
    z-index: 10;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px;
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-2);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 3px;
  }
  .row :global(.button) {
    height: 28px;
    margin-left: 3px;
    padding: 0 10px;
  }
  input {
    width: 200px;
    height: 28px;
    padding: 0 8px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--surface);
  }
  .count {
    width: 78px;
    padding-left: 6px;
    color: var(--text-3);
    font-size: var(--text-sm);
  }
</style>
