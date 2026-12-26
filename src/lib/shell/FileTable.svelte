<script lang="ts">
  import Pin from '@lucide/svelte/icons/pin';
  import PinOff from '@lucide/svelte/icons/pin-off';
  import { app } from '$lib/app.svelte';
  import { feedback } from '$lib/feedback.svelte';
  import { fileSize, folderOf, relativeTime } from '$lib/format';
  import { ipc } from '$lib/ipc';
  import type { RecentFile } from '$lib/types';
  import { KIND_COLOR, KIND_ICON } from './kinds';

  let { files, empty }: { files: RecentFile[]; empty: string } = $props();

  function menu(event: MouseEvent, file: RecentFile) {
    feedback.openMenu(event, [
      { label: 'Open', run: () => void app.open(file.path) },
      { label: file.pinned ? 'Unpin' : 'Pin', run: () => void app.pin(file) },
      { label: 'Show in folder', run: () => void ipc.revealFile(file.path).catch((e) => app.fail(e)) },
      'separator',
      { label: 'Remove from list', run: () => void app.forget(file) },
    ]);
  }
</script>

{#if files.length}
  <div class="table" role="table" aria-label="Files">
    <div class="row head" role="row">
      <span role="columnheader">Name</span><span role="columnheader">Opened</span><span role="columnheader">
        Size
      </span><span role="columnheader" class="sr-only">Pin</span>
    </div>
    {#each files as file (file.path)}
      {const Icon = $derived(KIND_ICON[file.kind])}
      <div class="row" role="row">
        <div role="cell" class="name-cell">
          <button
            type="button"
            class="open"
            onclick={() => void app.open(file.path)}
            oncontextmenu={(e) => menu(e, file)}
          >
            <span class="icon" style:color={KIND_COLOR[file.kind]}><Icon size={20} strokeWidth={1.6} /></span>
            <span class="text">
              <span class="name">{file.name}</span><span class="folder">{folderOf(file.path)}</span>
            </span>
          </button>
        </div>
        <span role="cell" class="meta">{relativeTime(file.openedAt)}</span>
        <span role="cell" class="meta">{fileSize(file.size)}</span>
        <span role="cell">
          <button
            type="button"
            class={['pin', { pinned: file.pinned }]}
            aria-label={file.pinned ? `Unpin ${file.name}` : `Pin ${file.name}`}
            data-tip={file.pinned ? 'Unpin' : 'Pin'}
            onclick={() => void app.pin(file)}
          >
            {#if file.pinned}<PinOff size={15} />{:else}<Pin size={15} />{/if}
          </button>
        </span>
      </div>
    {/each}
  </div>
{:else}
  <p class="empty">{empty}</p>
{/if}

<style>
  .table {
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    overflow: hidden;
  }
  .row {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 150px 80px 40px;
    align-items: center;
    min-height: 50px;
    padding: 0 8px 0 0;
  }
  .row + .row {
    border-top: 1px solid var(--border);
  }
  .row:not(.head):hover {
    background: var(--surface-3);
  }
  .head {
    min-height: 32px;
    padding-left: 16px;
    background: var(--surface-2);
    font-size: var(--text-sm);
    color: var(--text-3);
  }
  .open {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    height: 50px;
    padding: 0 16px;
    border: 0;
    background: none;
    text-align: left;
  }
  .icon {
    display: flex;
  }
  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .name,
  .folder {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .name {
    font-weight: 500;
  }
  .folder {
    font-size: var(--text-sm);
    color: var(--text-3);
  }
  .meta {
    font-size: var(--text-sm);
    color: var(--text-2);
  }
  .pin {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-3);
    opacity: 0;
  }
  .row:hover .pin,
  .pin:focus-visible,
  .pinned {
    opacity: 1;
  }
  .pin:hover {
    background: var(--pressed);
  }
  .pinned {
    color: var(--accent);
  }
  .empty {
    padding: 28px;
    border: 1px dashed var(--border-strong);
    border-radius: var(--radius-lg);
    color: var(--text-3);
    text-align: center;
  }
</style>
