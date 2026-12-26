<script lang="ts">
  import type { Tab } from '$lib/app.svelte';
  import { fileSize } from '$lib/format';
  import { asError, ipc } from '$lib/ipc';
  import { KIND_LABEL, type FileInfo } from '$lib/types';
  import Dialog from '$lib/ui/Dialog.svelte';

  let { tab, onclose }: { tab: Tab; onclose: () => void } = $props();
  let info = $state<FileInfo | null>(null);
  let error = $state('');
  const when = (ms: number | null) => (ms ? new Date(ms).toLocaleString() : 'Unknown');

  $effect(() => {
    if (tab.path)
      ipc.fileInfo(tab.path).then(
        (i) => (info = i),
        (e) => (error = asError(e).message),
      );
  });
</script>

<Dialog title="Properties" {onclose}>
  <dl>
    <dt>Name</dt>
    <dd>{tab.name}</dd>
    <dt>Type</dt>
    <dd>{KIND_LABEL[tab.kind]} (.{tab.format})</dd>
    <dt>Location</dt>
    <dd>{tab.path ?? 'Not saved yet'}</dd>
    {#if info}
      <dt>Size</dt>
      <dd>{fileSize(info.size)}</dd>
      <dt>Modified</dt>
      <dd>{when(info.modifiedAt)}</dd>
      <dt>Created</dt>
      <dd>{when(info.createdAt)}</dd>
      <dt>Read-only</dt>
      <dd>{info.readOnly ? 'Yes' : 'No'}</dd>
    {/if}
  </dl>
  {#if error}<p class="error">{error}</p>{/if}
  {#if tab.warnings.length}
    <h3>Compatibility notes</h3>
    <ul>
      {#each tab.warnings as warning (warning)}<li>{warning}</li>{/each}
    </ul>
  {/if}
</Dialog>

<style>
  dl {
    display: grid;
    grid-template-columns: 90px 1fr;
    gap: 8px 12px;
    margin: 0;
  }
  dt {
    color: var(--text-3);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
    user-select: text;
  }
  h3 {
    margin: 18px 0 6px;
    font-size: var(--text-md);
  }
  ul {
    margin: 0;
    padding-left: 18px;
    color: var(--text-2);
  }
  .error {
    margin-top: 10px;
    color: var(--danger);
  }
</style>
