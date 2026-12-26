<script lang="ts">
  import Download from '@lucide/svelte/icons/download';
  import Eye from '@lucide/svelte/icons/eye';
  import FilePlus from '@lucide/svelte/icons/file-plus';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import Info from '@lucide/svelte/icons/info';
  import Printer from '@lucide/svelte/icons/printer';
  import Redo from '@lucide/svelte/icons/redo-2';
  import Save from '@lucide/svelte/icons/save';
  import SaveAll from '@lucide/svelte/icons/save-all';
  import Undo from '@lucide/svelte/icons/undo-2';
  import X from '@lucide/svelte/icons/x';
  import type { Snippet } from 'svelte';
  import { app, canEdit, type Tab } from '$lib/app.svelte';
  import { KIND_LABEL, type Kind } from '$lib/types';
  import RibbonButton from '$lib/ui/RibbonButton.svelte';
  import RibbonGroup from '$lib/ui/RibbonGroup.svelte';
  import FileProperties from './FileProperties.svelte';
  import { KIND_COLOR } from './kinds';

  export interface RibbonTab {
    id: string;
    label: string;
    /** Shown only for a selection, such as a table. */
    contextual?: boolean;
  }
  interface Props {
    tab: Tab;
    tabs: RibbonTab[];
    current?: string;
    history?: { undo: () => void; redo: () => void; canUndo: boolean; canRedo: boolean };
    ribbon: Snippet<[string]>;
    children: Snippet;
    panel?: Snippet;
    status?: Snippet;
  }
  let { tab, tabs, current = $bindable('home'), history, ribbon, children, panel, status }: Props = $props();
  let propertiesOpen = $state(false);
  const editable = $derived(tab.kind !== 'pdf');
  const all = $derived([{ id: 'file', label: 'File' } as RibbonTab, ...tabs]);
  // A contextual tab can vanish while it is showing.
  const shown = $derived(all.some((t) => t.id === current) ? current : 'home');

  function onkeydown(event: KeyboardEvent) {
    if (event.key !== 'ArrowRight' && event.key !== 'ArrowLeft') return;
    const at = all.findIndex((t) => t.id === shown);
    const next = all[(at + (event.key === 'ArrowRight' ? 1 : -1) + all.length) % all.length];
    current = next.id;
    document.getElementById(`ribbon-${tab.id}-${next.id}`)?.focus();
  }
</script>

<div class="frame" style:--kind={KIND_COLOR[tab.kind]}>
  <div class="strip">
    {#if editable}
      <div class="quick" role="group" aria-label="Quick access">
        <RibbonButton
          icon={Save}
          label="Save"
          shortcut="Ctrl+S"
          disabled={tab.saving}
          onclick={() => void app.save(tab)}
        />
        {#if history}
          <RibbonButton
            icon={Undo}
            label="Undo"
            shortcut="Ctrl+Z"
            disabled={!history.canUndo}
            onclick={history.undo}
          />
          <RibbonButton
            icon={Redo}
            label="Redo"
            shortcut="Ctrl+Y"
            disabled={!history.canRedo}
            onclick={history.redo}
          />
        {/if}
      </div>
    {/if}
    <div class="ribbon-tabs" role="tablist" aria-label="Ribbon" tabindex="-1" {onkeydown}>
      {#each all as item (item.id)}
        <button
          class={{ contextual: item.contextual }}
          type="button"
          role="tab"
          id="ribbon-{tab.id}-{item.id}"
          aria-selected={shown === item.id}
          tabindex={shown === item.id ? 0 : -1}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => (current = item.id)}
        >
          {item.label}
        </button>
      {/each}
    </div>
  </div>
  <div class="ribbon" role="tabpanel" aria-label="{all.find((t) => t.id === shown)?.label} tools">
    {#if shown === 'file'}
      <RibbonGroup label="Files">
        <RibbonButton
          large
          icon={FilePlus}
          label="New"
          menu={() =>
            (['document', 'spreadsheet', 'presentation'] as Kind[])
              .filter(canEdit)
              .map((kind) => ({ label: KIND_LABEL[kind], run: () => void app.create(kind) }))}
        />
        <RibbonButton
          large
          icon={FolderOpen}
          label="Open"
          shortcut="Ctrl+O"
          onclick={() => void app.openDialog()}
        />
        {#if editable}
          <RibbonButton
            large
            icon={Save}
            label="Save"
            shortcut="Ctrl+S"
            disabled={tab.saving}
            onclick={() => void app.save(tab)}
          />
          <RibbonButton
            large
            icon={SaveAll}
            label="Save as"
            shortcut="Ctrl+Shift+S"
            onclick={() => void app.saveAs(tab)}
          />
        {/if}
      </RibbonGroup>
      {#if tab.editor.preparePrint}
        <RibbonGroup label="Output">
          {#if editable}
            <RibbonButton large icon={Download} label="Export PDF" onclick={() => void app.exportPdf(tab)} />
            <RibbonButton large icon={Eye} label="Preview" onclick={() => void app.printPreview(tab)} />
          {/if}
          <RibbonButton
            large
            icon={Printer}
            label="Print"
            shortcut="Ctrl+P"
            onclick={() => void app.print(tab)}
          />
        </RibbonGroup>
      {/if}
      <RibbonGroup label="Document">
        <RibbonButton large icon={Info} label="Properties" onclick={() => (propertiesOpen = true)} />
        <RibbonButton large icon={X} label="Close" shortcut="Ctrl+W" onclick={() => void app.close(tab)} />
      </RibbonGroup>
    {:else}
      {@render ribbon(shown)}
    {/if}
  </div>
  <div class="work">
    <div class="main">{@render children()}</div>
    {#if panel}{@render panel()}{/if}
  </div>
  {#if status}<div class="status" role="group" aria-label="Status bar">{@render status()}</div>{/if}
</div>

{#if propertiesOpen}<FileProperties {tab} onclose={() => (propertiesOpen = false)} />{/if}

<style>
  .frame {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .strip {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 36px;
    padding: 0 10px;
    background: var(--surface);
  }
  .quick {
    display: flex;
    gap: 1px;
    padding-right: 8px;
    border-right: 1px solid var(--border);
  }
  .ribbon-tabs {
    display: flex;
    align-self: stretch;
  }
  .ribbon-tabs button {
    position: relative;
    padding: 0 13px;
    border: 0;
    background: none;
    color: var(--text-2);
  }
  .ribbon-tabs button:hover {
    color: var(--text);
  }
  .ribbon-tabs [aria-selected='true'] {
    color: var(--kind);
    font-weight: 600;
  }
  .ribbon-tabs [aria-selected='true']::after {
    position: absolute;
    right: 11px;
    bottom: 1px;
    left: 11px;
    height: 2px;
    border-radius: 2px;
    background: var(--kind);
    content: '';
  }
  .contextual:not([aria-selected='true']) {
    color: var(--kind);
  }
  .ribbon {
    display: flex;
    flex: none;
    align-items: center;
    height: 74px;
    padding: 0 4px;
    overflow: auto hidden;
    border-bottom: 1px solid var(--border);
    background: var(--surface);
    scrollbar-width: none;
  }
  .work {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  .main {
    position: relative;
    flex: 1;
    min-width: 0;
  }
  .status {
    display: flex;
    flex: none;
    align-items: center;
    gap: 16px;
    height: 27px;
    padding: 0 12px;
    border-top: 1px solid var(--border);
    background: var(--surface);
    color: var(--text-2);
    font-size: var(--text-sm);
  }
  .status > :global(.push) {
    margin-left: auto;
  }
</style>
