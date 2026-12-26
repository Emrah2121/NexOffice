<script lang="ts">
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import { app, canEdit } from '$lib/app.svelte';
  import { relativeTime } from '$lib/format';
  import { TEMPLATES } from '$lib/templates';
  import { KIND_LABEL, type Kind } from '$lib/types';
  import Button from '$lib/ui/Button.svelte';
  import FileTable from './FileTable.svelte';
  import { KIND_COLOR, KIND_ICON } from './kinds';
  import SettingsPage from './SettingsPage.svelte';
  import Sidebar from './Sidebar.svelte';
  import TemplateGrid from './TemplateGrid.svelte';

  const CREATE = (['document', 'spreadsheet', 'presentation'] as Kind[]).filter(canEdit);
  const TITLES: Partial<Record<string, string>> = {
    recent: 'Recent files',
    document: 'Documents',
    spreadsheet: 'Spreadsheets',
    presentation: 'Presentations',
    pdf: 'PDF files',
  };
  const hour = new Date().getHours();
  const greeting =
    hour < 5 ? 'Good evening' : hour < 12 ? 'Good morning' : hour < 18 ? 'Good afternoon' : 'Good evening';
  const pinned = $derived(app.recent.filter((f) => f.pinned));
  const others = $derived(app.recent.filter((f) => !f.pinned));
  const view = $derived(app.homeView);
  const kind = $derived(
    ['document', 'spreadsheet', 'presentation', 'pdf'].includes(view) ? (view as Kind) : null,
  );
</script>

<div class="layout">
  <Sidebar />
  <main>
    {#if app.recovery.length}
      <section class="recovery" aria-label="Recovered work">
        <h2>Recovered work</h2>
        <p>NexOffice closed before these were saved. The original files were not changed.</p>
        {#each app.recovery as record (record.key)}
          <div class="record">
            <span><strong>{record.title}</strong> {relativeTime(record.savedAt)}</span>
            <Button tone="primary" onclick={() => void app.recover(record)}>Recover</Button>
            <Button tone="danger" onclick={() => void app.discardRecovery(record)}>Discard</Button>
          </div>
        {/each}
      </section>
    {/if}

    {#if view === 'settings'}
      <SettingsPage />
    {:else if view === 'templates'}
      <h1>Templates</h1>
      {#each CREATE as k (k)}
        {#if TEMPLATES.some((t) => t.kind === k)}
          <section>
            <h2>{KIND_LABEL[k]}s</h2>
            <TemplateGrid kind={k} />
          </section>
        {/if}
      {/each}
    {:else if view === 'home'}
      <h1 class="welcome">{greeting}</h1>
      <div class="create">
        {#each CREATE as k (k)}
          {const Icon = $derived(KIND_ICON[k])}
          <button
            type="button"
            data-create={k}
            style:--kind={KIND_COLOR[k]}
            onclick={() => void app.create(k)}
          >
            <span class="tile"><Icon size={24} strokeWidth={1.6} /></span>
            <span><strong>New {KIND_LABEL[k].toLowerCase()}</strong></span>
          </button>
        {/each}
        <button
          type="button"
          data-create="open"
          style:--kind="var(--text-2)"
          onclick={() => void app.openDialog()}
        >
          <span class="tile"><FolderOpen size={24} strokeWidth={1.6} /></span>
          <span><strong>Open a file</strong></span>
        </button>
      </div>
      {#if pinned.length}
        <section>
          <h2>Pinned</h2>
          <FileTable files={pinned} empty="" />
        </section>
      {/if}
      <section>
        <div class="heading">
          <h2>Recent</h2>
          {#if others.length > 6}<Button tone="ghost" onclick={() => app.showHome('recent')}>
              Show all
            </Button>{/if}
        </div>
        <FileTable
          files={others.slice(0, 6)}
          empty="Files you open appear here. You can also drop a file anywhere in this window."
        />
      </section>
      {#if CREATE.length}
        <section>
          <div class="heading">
            <h2>Templates</h2>
            <Button tone="ghost" onclick={() => app.showHome('templates')}>Show all</Button>
          </div>
          <TemplateGrid limit={6} />
        </section>
      {/if}
    {:else}
      <div class="heading top">
        <h1>{TITLES[view]}</h1>
        <div class="actions">
          <Button onclick={() => void app.openDialog(kind ?? undefined)}>Open file</Button>
          {#if kind && kind !== 'pdf' && canEdit(kind)}
            <Button tone="primary" onclick={() => void app.create(kind)}>
              New {KIND_LABEL[kind].toLowerCase()}
            </Button>
          {/if}
        </div>
      </div>
      <FileTable
        files={kind ? app.recent.filter((f) => f.kind === kind) : app.recent}
        empty={kind ? `No ${TITLES[view]?.toLowerCase()} opened yet.` : 'No files opened yet.'}
      />
    {/if}
  </main>
</div>

<style>
  .layout {
    display: flex;
    height: 100%;
  }
  main {
    flex: 1;
    min-width: 0;
    padding: 28px max(32px, calc((100% - 1040px) / 2)) 40px;
    overflow: auto;
  }
  h1 {
    margin-bottom: 16px;
    font: 600 var(--text-xl) / 1.3 var(--font-display);
  }
  .welcome {
    font-size: var(--text-2xl);
    letter-spacing: -0.01em;
  }
  h2 {
    font-size: var(--text-lg);
    font-weight: 600;
  }
  section {
    margin-top: 28px;
  }
  section > h2 {
    margin-bottom: 10px;
  }
  .heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 32px;
    margin-bottom: 8px;
  }
  .top {
    margin-bottom: 16px;
  }
  .top h1 {
    margin: 0;
  }
  .actions {
    display: flex;
    gap: 8px;
  }
  .create {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
    gap: 12px;
  }
  .create button {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 16px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--surface);
    box-shadow: var(--shadow-1);
    text-align: left;
    transition: border-color var(--speed);
  }
  .create button:hover {
    border-color: var(--kind);
  }
  .create strong {
    font-weight: 600;
  }
  .tile {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--kind) 12%, transparent);
    color: var(--kind);
  }
  .recovery {
    margin: 0 0 24px;
    padding: 14px 16px;
    border-radius: var(--radius-lg);
    background: var(--warning-bg);
  }
  .recovery p {
    margin: -6px 0 8px;
    color: var(--text-2);
  }
  .record {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 0;
  }
  .record span {
    flex: 1;
    color: var(--text-2);
  }
  .record strong {
    margin-right: 8px;
    color: var(--text);
  }
</style>
