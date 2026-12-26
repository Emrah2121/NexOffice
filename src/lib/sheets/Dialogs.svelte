<script lang="ts">
  import Button from '$lib/ui/Button.svelte';
  import Dialog from '$lib/ui/Dialog.svelte';
  import Field from '$lib/ui/Field.svelte';
  import { columnName, MAX_COLS, MAX_ROWS } from './address';
  import type { SheetEditor } from './editor.svelte';
  import { FUNCTIONS } from './functions';
  import { FORMATS } from './menus';
  import { PAPERS } from './print';
  import type { Area, PageSetup, SortKey } from './types';

  let { editor }: { editor: SheetEditor } = $props();
  const close = () => {
    editor.dialog = null;
    editor.focusGrid();
  };

  let query = $state('');
  let chosen = $state('SUM');
  const functions = $derived(
    FUNCTIONS.filter((f) => f.join(' ').toLowerCase().includes(query.trim().toLowerCase())),
  );
  const picked = $derived(functions.find((f) => f[0] === chosen) ?? functions[0]);

  let code = $state('General');
  let size = $state('');
  let page = $state<PageSetup>({
    landscape: false,
    paper: 9,
    fitWidth: false,
    gridLines: false,
    headings: false,
  });
  let sortArea = $state.raw<Area | null>(null);
  let sortKeys = $state<SortKey[]>([]);
  let header = $state(false);
  let headings = $state.raw<string[]>([]);

  $effect(() => {
    // Each dialog starts from the current selection.
    const dialog = editor.dialog;
    if (dialog === 'function') query = '';
    if (dialog === 'format') code = editor.style.format;
    if (dialog === 'page') page = { ...editor.sheet.page };
    if (dialog === 'height') size = String((editor.rows.size(editor.area.r1) * 3) / 4);
    if (dialog === 'width') size = String(Math.round((editor.cols.size(editor.area.c1) / 7) * 100) / 100);
    if (dialog === 'sort') void prepareSort();
  });

  async function prepareSort() {
    try {
      sortArea = null;
      const area = await editor.block();
      header = await editor.hasHeader(area);
      const cells = await editor.cells.read({ ...area, r2: area.r1, c2: Math.min(area.c2, area.c1 + 200) });
      headings = Array.from(
        { length: area.c2 - area.c1 + 1 },
        (_, i) => cells.find((c) => c.c === area.c1 + i)?.t ?? '',
      );
      const { col } = editor.selection;
      sortKeys = [{ col: col >= area.c1 && col <= area.c2 ? col : area.c1, descending: false }];
      sortArea = area;
    } catch (error) {
      editor.fail(error);
      close();
    }
  }
  const columnLabel = (col: number) => {
    const heading = header && sortArea ? headings[col - sortArea.c1] : '';
    return heading ? `${heading} (${columnName(col)})` : `Column ${columnName(col)}`;
  };

  function saveSize() {
    const rows = editor.dialog === 'height';
    const value = Number(size.replace(',', '.'));
    if (!Number.isFinite(value) || value <= 0 || value > (rows ? 409 : 255)) return;
    const [first, count] = editor.lines(rows);
    const last = Math.min(first + count, rows ? MAX_ROWS : MAX_COLS) - 1;
    editor.resize(rows, first, last, rows ? (value * 4) / 3 : value * 7);
    close();
  }
</script>

{#if editor.dialog === 'function'}
  {const insert = () => {
    if (!picked) return;
    const name = picked[0];
    close();
    void editor.insertFunction(name);
  }}
  <Dialog title="Insert function" width={520} onclose={close} onsubmit={insert}>
    <input
      class="search"
      data-autofocus
      aria-label="Search functions"
      placeholder="Search, for example: average, date, text"
      bind:value={query}
    />
    <div class="functions" role="listbox" aria-label="Functions">
      {#each functions as [name, , text, group] (name)}
        <button
          type="button"
          role="option"
          aria-selected={picked?.[0] === name}
          onclick={() => (chosen = name)}
          ondblclick={insert}
        >
          <b>{name}</b><span>{text}</span><small>{group}</small>
        </button>
      {:else}
        <p>No function matches. Other functions can still be typed.</p>
      {/each}
    </div>
    {#if picked}<p class="syntax"><code>={picked[0]}({picked[1]})</code></p>{/if}
    {#snippet footer()}
      <Button onclick={close}>Cancel</Button>
      <Button tone="primary" type="submit" disabled={!picked}>Insert</Button>
    {/snippet}
  </Dialog>
{:else if editor.dialog === 'format'}
  <Dialog
    title="Number format"
    onclose={close}
    onsubmit={() => {
      if (code.trim()) editor.format({ format: code.trim() });
      close();
    }}
  >
    <Field label="Common formats">
      <select bind:value={code}>
        {#if !FORMATS.some((f) => f.value === code)}<option value={code}>Custom</option>{/if}
        {#each FORMATS as f (f.value)}<option value={f.value}>{f.label}</option>{/each}
      </select>
    </Field>
    <Field
      label="Format code"
      hint="0 and # are digits, y m d h s are dates. Example: #,##0.00;[Red]-#,##0.00"
    >
      <input data-autofocus bind:value={code} spellcheck="false" maxlength="255" />
    </Field>
    {#snippet footer()}
      <Button onclick={close}>Cancel</Button>
      <Button tone="primary" type="submit">Apply</Button>
    {/snippet}
  </Dialog>
{:else if editor.dialog === 'height' || editor.dialog === 'width'}
  <Dialog
    title={editor.dialog === 'height' ? 'Row height' : 'Column width'}
    width={340}
    onclose={close}
    onsubmit={saveSize}
  >
    <Field
      label={editor.dialog === 'height' ? 'Height in points' : 'Width in characters'}
      hint={editor.dialog === 'height' ? 'Up to 409' : 'Up to 255'}
    >
      <input data-autofocus inputmode="decimal" bind:value={size} />
    </Field>
    {#snippet footer()}
      <Button onclick={close}>Cancel</Button>
      <Button tone="primary" type="submit">Apply</Button>
    {/snippet}
  </Dialog>
{:else if editor.dialog === 'page'}
  <Dialog
    title="Page setup"
    onclose={close}
    onsubmit={() => {
      void editor.apply({ do: 'pageSetup', sheet: editor.index, page: { ...page } });
      close();
    }}
  >
    <Field label="Paper">
      <select bind:value={page.paper} data-autofocus>
        {#if !PAPERS.some((p) => p.id === page.paper)}<option value={page.paper}>As in the file</option>{/if}
        {#each PAPERS as p (p.id)}<option value={p.id}>{p.name} ({p.width} × {p.height} mm)</option>{/each}
      </select>
    </Field>
    <Field label="Orientation">
      <select
        value={page.landscape ? 'landscape' : 'portrait'}
        onchange={(e) => (page.landscape = e.currentTarget.value === 'landscape')}
      >
        <option value="portrait">Portrait</option>
        <option value="landscape">Landscape</option>
      </select>
    </Field>
    <label class="check">
      <input type="checkbox" bind:checked={page.fitWidth} /> Fit all columns on one page
    </label>
    <label class="check"><input type="checkbox" bind:checked={page.gridLines} /> Print gridlines</label>
    <label class="check">
      <input type="checkbox" bind:checked={page.headings} /> Print row and column headings
    </label>
    {#snippet footer()}
      <Button onclick={close}>Cancel</Button>
      <Button tone="primary" type="submit">Apply</Button>
    {/snippet}
  </Dialog>
{:else if editor.dialog === 'sort' && sortArea}
  {const area = $derived(sortArea)}
  <Dialog
    title="Sort"
    width={480}
    onclose={close}
    onsubmit={() => {
      const keys = sortKeys.map((k) => ({ ...k }));
      void editor.apply({ do: 'sort', sheet: editor.index, area, keys, header });
      close();
    }}
  >
    <label class="check">
      <input type="checkbox" bind:checked={header} /> The first row contains headings
    </label>
    {#each sortKeys as key, i (i)}
      <div class="key">
        <span>{i ? 'then by' : 'Sort by'}</span>
        <select aria-label="Column" bind:value={key.col}>
          {#each { length: Math.min(200, area.c2 - area.c1 + 1) }, n (n)}
            <option value={area.c1 + n}>{columnLabel(area.c1 + n)}</option>
          {/each}
        </select>
        <select
          aria-label="Order"
          value={key.descending ? 'desc' : 'asc'}
          onchange={(e) => (key.descending = e.currentTarget.value === 'desc')}
        >
          <option value="asc">Smallest first</option>
          <option value="desc">Largest first</option>
        </select>
        <Button disabled={sortKeys.length === 1} onclick={() => sortKeys.splice(i, 1)}>Remove</Button>
      </div>
    {/each}
    <Button
      disabled={sortKeys.length >= 5}
      onclick={() =>
        sortKeys.push({ col: Math.min(area.c2, sortKeys[sortKeys.length - 1].col + 1), descending: false })}
    >
      Add a level
    </Button>
    {#snippet footer()}
      <Button onclick={close}>Cancel</Button>
      <Button tone="primary" type="submit">Sort</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .search {
    width: 100%;
    height: 32px;
    padding: 0 10px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--surface);
  }
  .functions {
    height: 270px;
    margin: 10px 0;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }
  .functions button {
    display: grid;
    grid-template-columns: 120px 1fr auto;
    align-items: center;
    width: 100%;
    min-height: 28px;
    padding: 3px 10px;
    border: 0;
    background: none;
    text-align: left;
  }
  .functions button:hover {
    background: var(--hover);
  }
  .functions [aria-selected='true'] {
    background: var(--selected);
    color: var(--selected-text);
  }
  .functions small {
    color: var(--text-3);
  }
  .functions p {
    padding: 14px;
    color: var(--text-3);
  }
  .syntax {
    color: var(--text-2);
  }
  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 10px;
  }
  .key {
    display: grid;
    grid-template-columns: 60px 1fr 130px auto;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;
  }
  .key select {
    height: 32px;
    padding: 0 6px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--surface);
  }
</style>
