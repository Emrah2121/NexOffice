<script lang="ts">
  import Check from '@lucide/svelte/icons/check';
  import SquareFunction from '@lucide/svelte/icons/square-function';
  import X from '@lucide/svelte/icons/x';
  import { onMount } from 'svelte';
  import { feedback } from '$lib/feedback.svelte';
  import RibbonButton from '$lib/ui/RibbonButton.svelte';
  import type { SheetEditor } from './editor.svelte';

  let { editor }: { editor: SheetEditor } = $props();
  let field: HTMLTextAreaElement;
  let name = $state<string | null>(null);
  const text = $derived(editor.draft?.text ?? editor.detail?.input ?? '');
  const lines = $derived(Math.min(5, text.split('\n').length));

  onMount(() => {
    editor.focusBar = () => field.focus();
    return () => (editor.focusBar = () => {});
  });
  // The field keeps its caret, which setting an equal value would move.
  $effect(() => {
    if (field.value !== text) field.value = text;
  });

  async function onfocus() {
    editor.field = () => field;
    const caret = field.selectionStart;
    if (editor.draft) editor.draft = { ...editor.draft, bar: true, quick: false };
    else {
      await editor.edit(undefined, true);
      requestAnimationFrame(() => field.setSelectionRange(caret, field.selectionEnd));
    }
  }
  function onkeydown(event: KeyboardEvent) {
    if (event.isComposing) return;
    const { key, altKey, shiftKey } = event;
    if (key === 'Escape') {
      event.stopPropagation();
      editor.cancel();
    } else if (key === 'Enter' && altKey) {
      event.preventDefault();
      field.setRangeText('\n', field.selectionStart, field.selectionEnd, 'end');
      editor.type(field.value);
    } else if (key === 'Tab' && event.ctrlKey) {
      // Goes on to the next document.
      editor.commit();
    } else if (key === 'Enter' || key === 'Tab') {
      event.preventDefault();
      editor.commit();
      if (key === 'Enter') editor.advance(shiftKey ? -1 : 1, 0);
      else editor.advance(0, shiftKey ? -1 : 1);
    } else if (event.ctrlKey && 'zybiu'.includes(key.toLowerCase())) {
      // These belong to the text here, not to the sheet.
      event.stopPropagation();
      if ('biu'.includes(key.toLowerCase())) event.preventDefault();
    }
  }
</script>

<div class="bar">
  <input
    class="name"
    aria-label="Selected range. Type a range to go there."
    spellcheck="false"
    value={name ?? editor.where}
    onfocus={(e) => {
      name = editor.where;
      e.currentTarget.select();
    }}
    oninput={(e) => (name = e.currentTarget.value)}
    onblur={() => (name = null)}
    onkeydown={(e) => {
      if (e.key === 'Escape') editor.focusGrid();
      if (e.key !== 'Enter') return;
      e.preventDefault();
      if (editor.visit(e.currentTarget.value)) editor.focusGrid();
      else feedback.toast('Type a cell or range such as B4 or A1:C10.', 'info');
    }}
  />
  <div class="buttons">
    <RibbonButton icon={X} label="Cancel" disabled={!editor.draft} onclick={() => editor.cancel()} />
    <RibbonButton icon={Check} label="Enter" disabled={!editor.draft} onclick={() => editor.commit()} />
    <RibbonButton
      icon={SquareFunction}
      label="Insert function"
      shortcut="Shift+F3"
      onclick={() => (editor.dialog = 'function')}
    />
  </div>
  <textarea
    bind:this={field}
    aria-label="Formula bar"
    spellcheck="false"
    rows={lines}
    {onfocus}
    oninput={() => editor.type(field.value)}
    {onkeydown}></textarea>
</div>

<style>
  .bar {
    display: flex;
    flex: none;
    align-items: flex-start;
    border-bottom: 1px solid var(--border);
    background: var(--surface);
  }
  .name,
  textarea {
    height: 28px;
    padding: 0 10px;
    border: 0;
    background: none;
  }
  .name {
    width: 112px;
    border-right: 1px solid var(--border);
  }
  .buttons {
    display: flex;
    height: 28px;
    padding: 1px 6px;
    border-right: 1px solid var(--border);
  }
  textarea {
    flex: 1;
    height: auto;
    min-height: 28px;
    padding-block: 5px;
    line-height: 18px;
    resize: none;
    font-family: 'Cascadia Mono', Consolas, var(--font-ui);
    font-size: var(--text-md);
  }
</style>
