<script lang="ts">
  import ArrowDown from '@lucide/svelte/icons/arrow-down';
  import ArrowUp from '@lucide/svelte/icons/arrow-up';
  import CaseSensitive from '@lucide/svelte/icons/case-sensitive';
  import WholeWord from '@lucide/svelte/icons/whole-word';
  import X from '@lucide/svelte/icons/x';
  import { onMount } from 'svelte';
  import RibbonButton from '$lib/ui/RibbonButton.svelte';
  import type { PdfEditor } from './editor.svelte';

  let { editor, onclose }: { editor: PdfEditor; onclose: () => void } = $props();
  let field: HTMLInputElement;
  let text = $state('');
  let matchCase = $state(false);
  let wholeWord = $state(false);
  const { current, total, searching } = $derived(editor.matches);

  onMount(() => {
    field.focus();
    return () => {
      editor.viewer?.endSearch();
      editor.matches = { current: 0, total: 0, searching: false };
    };
  });
  const search = (again = false, back = false) =>
    editor.viewer?.search({ text, matchCase, wholeWord }, again, back);
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="find"
  role="search"
  aria-label="Find in this document"
  onkeydown={(e) => {
    if (e.key !== 'Escape') return;
    e.stopPropagation();
    onclose();
  }}
>
  <input
    bind:this={field}
    bind:value={text}
    aria-label="Find"
    placeholder="Find in this document"
    spellcheck="false"
    oninput={() => search()}
    onkeydown={(e) => {
      if (e.key !== 'Enter') return;
      e.preventDefault();
      search(true, e.shiftKey);
    }}
  />
  <span class="count" aria-live="polite">
    {!text ? '' : total ? `${current} of ${total}` : searching ? 'Searching…' : 'No matches'}
  </span>
  <RibbonButton
    icon={CaseSensitive}
    label="Match case"
    active={matchCase}
    onclick={() => ((matchCase = !matchCase), search())}
  />
  <RibbonButton
    icon={WholeWord}
    label="Whole words"
    active={wholeWord}
    onclick={() => ((wholeWord = !wholeWord), search())}
  />
  <RibbonButton icon={ArrowUp} label="Previous match" disabled={!total} onclick={() => search(true, true)} />
  <RibbonButton icon={ArrowDown} label="Next match" disabled={!total} onclick={() => search(true)} />
  <RibbonButton icon={X} label="Close" onclick={onclose} />
</div>

<style>
  .find {
    position: absolute;
    top: 12px;
    right: 28px;
    z-index: 10;
    display: flex;
    align-items: center;
    gap: 3px;
    padding: 8px;
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-2);
  }
  input {
    width: 210px;
    height: 28px;
    padding: 0 8px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--surface);
  }
  .count {
    width: 84px;
    padding-left: 6px;
    color: var(--text-3);
    font-size: var(--text-sm);
  }
</style>
