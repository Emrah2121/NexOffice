<script lang="ts">
  import Button from '$lib/ui/Button.svelte';
  import Dialog from '$lib/ui/Dialog.svelte';
  import Field from '$lib/ui/Field.svelte';
  import { linkRange } from './commands';
  import type { WriterEditor } from './editor.svelte';
  import { normaliseLink, PAGE_SIZES } from './pages';
  import type { HeaderFooter } from './types';

  let { editor }: { editor: WriterEditor } = $props();

  let href = $state('');
  let label = $state('');
  let linkError = $state('');
  let hasLink = $state(false);
  $effect(() => {
    if (!editor.linkOpen) return;
    const range = linkRange(editor.state);
    const { from, to } = range ?? editor.state.selection;
    hasLink = range !== null;
    href = range?.href ?? '';
    label = editor.state.doc.textBetween(from, to, ' ');
    linkError = '';
  });
  function saveLink() {
    const url = normaliseLink(href);
    if (!url) {
      linkError = 'Enter a web address, an email address, or #bookmark.';
      return;
    }
    editor.linkOpen = false;
    editor.setLink(url, label);
  }

  let page = $state({ ...editorPage() });
  let pageError = $state('');
  function editorPage() {
    return editor.page;
  }
  $effect(() => {
    if (editor.pageOpen) {
      page = { ...editor.page };
      pageError = '';
    }
  });
  const sizeName = $derived(
    PAGE_SIZES.find(
      (s) =>
        Math.abs(Math.min(page.width, page.height) - s.width) < 1 &&
        Math.abs(Math.max(page.width, page.height) - s.height) < 1,
    )?.name ?? 'custom',
  );
  function savePage() {
    const values = Object.values(page);
    if (values.some((v) => !Number.isFinite(v) || v < 0) || page.width < 25 || page.height < 25) {
      pageError = 'Every value must be a number, and the page at least 25 mm wide and high.';
    } else if (page.left + page.right > page.width - 10 || page.top + page.bottom > page.height - 10) {
      pageError = 'The margins leave no room for text.';
    } else {
      editor.pageOpen = false;
      editor.setPage({ ...page });
    }
  }
  const SIDES = ['top', 'bottom', 'left', 'right'] as const;

  interface Draft {
    text: string;
    align: string;
  }
  let drafts = $state<Record<'header' | 'footer', Draft>>({
    header: { text: '', align: 'left' },
    footer: { text: '', align: 'left' },
  });
  $effect(() => {
    if (!editor.headerOpen) return;
    const draft = (h: HeaderFooter): Draft => ({
      text: h.paragraphs.map((p) => p.text).join('\n'),
      align: h.paragraphs[0]?.align ?? 'left',
    });
    drafts = { header: draft(editor.header), footer: draft(editor.footer) };
  });
  function saveHeaders() {
    for (const which of ['header', 'footer'] as const) {
      const { text, align } = drafts[which];
      const old = editor[which];
      const paragraphs = text.trim()
        ? text.split('\n').map((t) => ({ text: t, align: align === 'left' ? null : align }))
        : [];
      if (JSON.stringify(paragraphs) !== JSON.stringify(old.paragraphs))
        editor.setHeaderFooter(which, paragraphs);
    }
    editor.headerOpen = false;
  }
</script>

{#if editor.linkOpen}
  <Dialog
    title={hasLink ? 'Edit link' : 'Insert link'}
    onclose={() => (editor.linkOpen = false)}
    onsubmit={saveLink}
  >
    <Field label="Address">
      <input data-autofocus bind:value={href} placeholder="https://" spellcheck="false" />
    </Field>
    <Field label="Text to show"><input bind:value={label} /></Field>
    {#if linkError}<p class="error" role="alert">{linkError}</p>{/if}
    {#snippet footer()}
      {#if hasLink}
        <Button
          tone="danger"
          onclick={() => {
            editor.linkOpen = false;
            editor.removeLink();
          }}
        >
          Remove link
        </Button>
      {/if}
      <Button onclick={() => (editor.linkOpen = false)}>Cancel</Button>
      <Button tone="primary" type="submit">Save</Button>
    {/snippet}
  </Dialog>
{/if}

{#if editor.pageOpen}
  <Dialog title="Page setup" onclose={() => (editor.pageOpen = false)} onsubmit={savePage}>
    <div class="columns">
      <Field label="Paper size">
        <select
          value={sizeName}
          onchange={(e) => {
            const size = PAGE_SIZES.find((s) => s.name === e.currentTarget.value);
            if (!size) return;
            const wide = page.width > page.height;
            page.width = wide ? size.height : size.width;
            page.height = wide ? size.width : size.height;
          }}
        >
          {#each PAGE_SIZES as size (size.name)}<option value={size.name}>{size.name}</option>{/each}
          <option value="custom">Custom</option>
        </select>
      </Field>
      <Field label="Orientation">
        <select
          value={page.width > page.height ? 'landscape' : 'portrait'}
          onchange={(e) => {
            const wide = e.currentTarget.value === 'landscape';
            if (wide !== page.width > page.height) [page.width, page.height] = [page.height, page.width];
          }}
        >
          <option value="portrait">Portrait</option>
          <option value="landscape">Landscape</option>
        </select>
      </Field>
      <Field label="Width (mm)"><input type="number" step="any" bind:value={page.width} /></Field>
      <Field label="Height (mm)"><input type="number" step="any" bind:value={page.height} /></Field>
      {#each SIDES as side (side)}
        <Field label="{side[0].toUpperCase()}{side.slice(1)} margin (mm)">
          <input type="number" step="any" bind:value={page[side]} />
        </Field>
      {/each}
    </div>
    {#if editor.sections > 1}<p class="note">
        This document has {editor.sections} sections. The change applies to the last one.
      </p>{/if}
    {#if pageError}<p class="error" role="alert">{pageError}</p>{/if}
    {#snippet footer()}
      <Button onclick={() => (editor.pageOpen = false)}>Cancel</Button>
      <Button tone="primary" type="submit">Apply</Button>
    {/snippet}
  </Dialog>
{/if}

{#if editor.headerOpen}
  <Dialog
    title="Header and footer"
    width={520}
    onclose={() => (editor.headerOpen = false)}
    onsubmit={saveHeaders}
  >
    {#each ['header', 'footer'] as const as which (which)}
      <Field label={which === 'header' ? 'Header' : 'Footer'}>
        <textarea rows="2" bind:value={drafts[which].text}></textarea>
      </Field>
      <div class="tools">
        <Button onclick={() => (drafts[which].text += '{page}')}>Page number</Button>
        <Button onclick={() => (drafts[which].text += '{pages}')}>Page count</Button>
        <select aria-label="{which} alignment" bind:value={drafts[which].align}>
          <option value="left">Left</option>
          <option value="center">Centre</option>
          <option value="right">Right</option>
        </select>
      </div>
      {#if editor[which].complex}
        <p class="note">
          The original {which} has pictures, tables or special pages. It is kept unless you change the text here,
          which replaces it.
        </p>
      {/if}
    {/each}
    {#snippet footer()}
      <Button onclick={() => (editor.headerOpen = false)}>Cancel</Button>
      <Button tone="primary" type="submit">Apply</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .columns {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0 16px;
  }
  .tools {
    display: flex;
    gap: 8px;
    margin: -4px 0 14px;
  }
  .tools select {
    height: 32px;
    padding: 0 8px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--surface);
  }
  .error {
    color: var(--danger);
  }
  .note {
    margin-bottom: 12px;
    padding: 8px 10px;
    border-radius: var(--radius-md);
    background: var(--warning-bg);
    color: var(--warning);
    font-size: var(--text-sm);
  }
</style>
