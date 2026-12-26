<script lang="ts">
  import ArrowDown from '@lucide/svelte/icons/arrow-down';
  import ArrowUp from '@lucide/svelte/icons/arrow-up';
  import CaseSensitive from '@lucide/svelte/icons/case-sensitive';
  import WholeWord from '@lucide/svelte/icons/whole-word';
  import X from '@lucide/svelte/icons/x';
  import { onMount } from 'svelte';
  import { feedback } from '$lib/feedback.svelte';
  import Button from '$lib/ui/Button.svelte';
  import RibbonButton from '$lib/ui/RibbonButton.svelte';
  import type { WriterEditor } from './editor.svelte';
  import { replaceAll, replaceCurrent, searchState, setQuery, step } from './search';

  let { editor }: { editor: WriterEditor } = $props();
  let field: HTMLInputElement;
  let text = $state('');
  let replacement = $state('');
  let matchCase = $state(false);
  let wholeWord = $state(false);
  const found = $derived.by(() => {
    void editor.version;
    return searchState(editor.state);
  });

  onMount(() => {
    const { from, to, empty } = editor.state.selection;
    const selected = empty ? '' : editor.state.doc.textBetween(from, to, ' ');
    if (selected && selected.length < 100) text = selected;
    apply();
    field.focus();
    field.select();
    return () => editor.dispatch(setQuery(editor.state, { text: '', matchCase, wholeWord }));
  });

  function apply() {
    editor.dispatch(setQuery(editor.state, { text, matchCase, wholeWord }));
  }
  function go(by: number) {
    const tr = step(editor.state, by);
    if (tr) editor.dispatch(tr);
  }
  function replace() {
    const tr = replaceCurrent(editor.state, replacement);
    if (tr) editor.dispatch(tr);
  }
  function all() {
    const { tr, count } = replaceAll(editor.state, replacement);
    if (count) editor.dispatch(tr);
    feedback.toast(count === 1 ? 'Replaced 1 match' : `Replaced ${count} matches`, 'success');
  }
  function close() {
    editor.findOpen = false;
    editor.view?.focus();
  }
  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.stopPropagation();
      close();
    }
  }
</script>

<!-- Escape is handled once for every control inside. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="find" role="search" aria-label="Find and replace" {onkeydown}>
  <div class="row">
    <input
      bind:this={field}
      bind:value={text}
      aria-label="Find"
      placeholder="Find"
      spellcheck="false"
      oninput={apply}
      onkeydown={(e) => {
        if (e.key !== 'Enter') return;
        e.preventDefault();
        go(e.shiftKey ? -1 : 1);
      }}
    />
    <span class="count" aria-live="polite">
      {text ? (found?.matches.length ? `${found.current + 1} of ${found.matches.length}` : 'No matches') : ''}
    </span>
    <RibbonButton
      icon={CaseSensitive}
      label="Match case"
      active={matchCase}
      onclick={() => ((matchCase = !matchCase), apply())}
    />
    <RibbonButton
      icon={WholeWord}
      label="Whole words"
      active={wholeWord}
      onclick={() => ((wholeWord = !wholeWord), apply())}
    />
    <RibbonButton icon={ArrowUp} label="Previous match" onclick={() => go(-1)} />
    <RibbonButton icon={ArrowDown} label="Next match" onclick={() => go(1)} />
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
          replace();
        }}
      />
      <Button onclick={replace} disabled={!found?.matches.length}>Replace</Button>
      <Button onclick={all} disabled={!found?.matches.length}>Replace all</Button>
    </div>
  {/if}
</div>

<style>
  .find {
    position: absolute;
    top: 10px;
    right: 22px;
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
