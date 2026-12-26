<script lang="ts">
  import ChevronLeft from '@lucide/svelte/icons/chevron-left';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import Plus from '@lucide/svelte/icons/plus';
  import { tick } from 'svelte';
  import { feedback, type MenuEntry } from '$lib/feedback.svelte';
  import RibbonButton from '$lib/ui/RibbonButton.svelte';
  import type { SheetEditor } from './editor.svelte';

  let { editor }: { editor: SheetEditor } = $props();
  let strip: HTMLDivElement;
  let renaming = $state<number | null>(null);
  let drop = $state<number | null>(null);
  const tabs = $derived(
    editor.info.sheets
      .map((sheet, index) => ({ sheet, index }))
      .filter((t) => !t.sheet.hidden && !t.sheet.foreign),
  );
  const hidden = $derived(
    editor.info.sheets
      .map((sheet, index) => ({ sheet, index }))
      .filter((t) => t.sheet.hidden && !t.sheet.foreign),
  );

  $effect(() => {
    void editor.index;
    void tick().then(() =>
      strip?.querySelector('[aria-selected=true]')?.scrollIntoView({ inline: 'nearest' }),
    );
  });

  async function rename(index: number) {
    renaming = index;
    await tick();
    const input = strip.querySelector('input');
    input?.focus();
    input?.select();
  }
  function finish(index: number, name: string) {
    if (renaming === null) return;
    renaming = null;
    editor.focusGrid();
    if (name.trim() && name.trim() !== editor.info.sheets[index].name) {
      void editor.apply({ do: 'renameSheet', sheet: index, name: name.trim() });
    }
  }
  async function remove(index: number) {
    const { name, used } = editor.info.sheets[index];
    if (used[0]) {
      const choice = await feedback.ask('Delete sheet?', `“${name}” and everything on it will be deleted.`, [
        { id: 'delete', label: 'Delete', tone: 'danger' },
      ]);
      if (choice !== 'delete') return;
    }
    void editor.apply({ do: 'deleteSheet', sheet: index });
  }
  const menu = (index: number): MenuEntry[] => [
    { label: 'Rename', run: () => void rename(index) },
    { label: 'Duplicate', run: () => void editor.apply({ do: 'duplicateSheet', sheet: index }) },
    {
      label: 'Move left',
      disabled: index === 0,
      run: () => void editor.apply({ do: 'moveSheet', sheet: index, to: index - 1 }),
    },
    {
      label: 'Move right',
      disabled: index === editor.info.sheets.length - 1,
      run: () => void editor.apply({ do: 'moveSheet', sheet: index, to: index + 1 }),
    },
    'separator',
    {
      label: 'Hide',
      disabled: tabs.length < 2,
      run: () => void editor.apply({ do: 'showSheet', sheet: index, visible: false }),
    },
    ...hidden.map((h) => ({
      label: `Show “${h.sheet.name}”`,
      run: () => void editor.apply({ do: 'showSheet', sheet: h.index, visible: true }),
    })),
    'separator',
    { label: 'Delete', danger: true, disabled: tabs.length < 2, run: () => void remove(index) },
  ];

  /** The sheet in front of which a dragged tab would land. */
  function target(x: number): number {
    for (const [i, element] of [...strip.querySelectorAll<HTMLElement>('[role=tab]')].entries()) {
      const box = element.getBoundingClientRect();
      if (x < box.left + box.width / 2) return i;
    }
    return tabs.length;
  }
  function press(event: PointerEvent, index: number) {
    if (event.button !== 0) return;
    editor.activate(index);
    const element = event.currentTarget as HTMLElement;
    const from = event.clientX;
    element.setPointerCapture(event.pointerId);
    const move = (e: PointerEvent) => {
      if (Math.abs(e.clientX - from) > 5 || drop !== null) drop = target(e.clientX);
    };
    element.addEventListener('pointermove', move);
    element.addEventListener(
      'lostpointercapture',
      () => {
        element.removeEventListener('pointermove', move);
        const at = drop;
        drop = null;
        if (at === null) return;
        const place = tabs.findIndex((t) => t.index === index);
        const to = tabs[at > place ? at - 1 : at]?.index;
        if (to !== undefined && to !== index) void editor.apply({ do: 'moveSheet', sheet: index, to });
      },
      { once: true },
    );
  }
  function onkeydown(event: KeyboardEvent, index: number) {
    if (event.key === 'ArrowRight') editor.stepSheet(1);
    else if (event.key === 'ArrowLeft') editor.stepSheet(-1);
    else if (event.key === 'F2') void rename(index);
    else if (event.key === 'Delete' && tabs.length > 1) void remove(index);
    else return;
    event.preventDefault();
    void tick().then(() => strip.querySelector<HTMLElement>('[aria-selected=true]')?.focus());
  }
</script>

<div class="sheets">
  <RibbonButton
    icon={ChevronLeft}
    label="Previous sheet"
    shortcut="Ctrl+PageUp"
    disabled={tabs[0]?.index === editor.index}
    onclick={() => editor.stepSheet(-1)}
  />
  <RibbonButton
    icon={ChevronRight}
    label="Next sheet"
    shortcut="Ctrl+PageDown"
    disabled={tabs.at(-1)?.index === editor.index}
    onclick={() => editor.stepSheet(1)}
  />
  <div class="strip" role="tablist" aria-label="Sheets" bind:this={strip}>
    {#each tabs as { sheet, index }, i (index)}
      {#if renaming === index}
        <input
          aria-label="Sheet name"
          maxlength="31"
          value={sheet.name}
          onblur={(e) => finish(index, e.currentTarget.value)}
          onkeydown={(e) => {
            if (e.key === 'Enter') finish(index, e.currentTarget.value);
            if (e.key === 'Escape') {
              renaming = null;
              editor.focusGrid();
            }
          }}
        />
      {:else}
        <button
          type="button"
          role="tab"
          class={{ before: drop === i, after: drop === tabs.length && i === tabs.length - 1 }}
          aria-selected={index === editor.index}
          tabindex={index === editor.index ? 0 : -1}
          onpointerdown={(e) => press(e, index)}
          ondblclick={() => void rename(index)}
          onkeydown={(e) => onkeydown(e, index)}
          oncontextmenu={(e) => {
            editor.activate(index);
            feedback.openMenu(e, menu(index));
          }}
        >
          {sheet.name}
        </button>
      {/if}
    {/each}
  </div>
  <RibbonButton
    icon={Plus}
    label="Add sheet"
    shortcut="Shift+F11"
    onclick={() => void editor.apply({ do: 'addSheet' })}
  />
</div>

<style>
  .sheets {
    display: flex;
    flex: 0 1 auto;
    align-items: center;
    min-width: 120px;
    max-width: 62%;
    padding: 0 4px;
  }
  .strip {
    display: flex;
    overflow: auto hidden;
    scrollbar-width: none;
  }
  .strip button {
    position: relative;
    flex: none;
    height: 28px;
    max-width: 200px;
    padding: 0 14px;
    overflow: hidden;
    border: 0;
    border-right: 1px solid var(--border);
    background: none;
    color: var(--text-2);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .strip button:first-child {
    border-left: 1px solid var(--border);
  }
  .strip button:hover {
    background: var(--hover);
  }
  .strip [aria-selected='true'] {
    background: var(--surface);
    box-shadow: inset 0 2px var(--sheets);
    color: var(--sheets);
    font-weight: 600;
  }
  .strip .before {
    box-shadow: inset 3px 0 var(--sheets);
  }
  .strip .after {
    box-shadow: inset -3px 0 var(--sheets);
  }
  input {
    width: 120px;
    height: 26px;
    padding: 0 8px;
    border: 1px solid var(--focus);
    background: var(--surface);
  }
</style>
