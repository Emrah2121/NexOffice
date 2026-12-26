<script lang="ts">
  import Button from '$lib/ui/Button.svelte';
  import Dialog from '$lib/ui/Dialog.svelte';
  import Field from '$lib/ui/Field.svelte';
  import type { PdfEditor } from './editor.svelte';
  import { parsePages } from './pages';

  let { editor }: { editor: PdfEditor } = $props();
  let text = $state('');
  const pages = $derived(parsePages(text.trim() || `1-${editor.count}`, editor.count));
  const submit = () => pages && editor.asking?.(pages);
</script>

<Dialog title="Print" onclose={() => editor.asking?.(null)} onsubmit={submit}>
  <Field
    label="Pages"
    hint={pages
      ? pages.length === 1
        ? '1 page'
        : `${pages.length} pages`
      : `Use numbers from 1 to ${editor.count}.`}
  >
    <input data-autofocus bind:value={text} placeholder="All, or for example 1-3, 8" />
  </Field>
  <div class="quick">
    <Button onclick={() => (text = '')}>All</Button>
    <Button onclick={() => (text = String(editor.page))}>This page</Button>
  </div>
  {#snippet footer()}
    <Button onclick={() => editor.asking?.(null)}>Cancel</Button>
    <Button tone="primary" type="submit" disabled={!pages}>Continue</Button>
  {/snippet}
</Dialog>

<style>
  .quick {
    display: flex;
    gap: 8px;
  }
</style>
