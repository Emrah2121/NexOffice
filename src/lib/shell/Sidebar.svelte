<script lang="ts">
  import Clock from '@lucide/svelte/icons/clock';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import House from '@lucide/svelte/icons/house';
  import LayoutTemplate from '@lucide/svelte/icons/layout-template';
  import PanelLeft from '@lucide/svelte/icons/panel-left';
  import Settings from '@lucide/svelte/icons/settings';
  import { app, type HomeView } from '$lib/app.svelte';
  import { settings } from '$lib/settings.svelte';
  import { KIND_ICON } from './kinds';

  const ITEMS: { id: HomeView; label: string; icon: typeof House }[] = [
    { id: 'home', label: 'Home', icon: House },
    { id: 'recent', label: 'Recent', icon: Clock },
    { id: 'document', label: 'Documents', icon: KIND_ICON.document },
    { id: 'spreadsheet', label: 'Spreadsheets', icon: KIND_ICON.spreadsheet },
    { id: 'presentation', label: 'Presentations', icon: KIND_ICON.presentation },
    { id: 'pdf', label: 'PDF', icon: KIND_ICON.pdf },
    { id: 'templates', label: 'Templates', icon: LayoutTemplate },
  ];
  const collapsed = $derived(settings.values.sidebarCollapsed);
</script>

<nav class={{ collapsed }} aria-label="Main">
  <button
    type="button"
    class="open"
    aria-label="Open file"
    data-tip={collapsed ? 'Open file (Ctrl+O)' : undefined}
    onclick={() => void app.openDialog()}
  >
    <FolderOpen size={16} />{#if !collapsed}<span>Open file</span>{/if}
  </button>
  {#each ITEMS as item (item.id)}
    <button
      type="button"
      class="item"
      aria-label={item.label}
      aria-current={app.homeView === item.id ? 'page' : undefined}
      data-tip={collapsed ? item.label : undefined}
      data-view={item.id}
      onclick={() => app.showHome(item.id)}
    >
      <item.icon size={17} />{#if !collapsed}<span>{item.label}</span>{/if}
    </button>
  {/each}
  <div class="space"></div>
  <button
    type="button"
    class="item"
    aria-label="Settings"
    aria-current={app.homeView === 'settings' ? 'page' : undefined}
    data-tip={collapsed ? 'Settings' : undefined}
    data-view="settings"
    onclick={() => app.showHome('settings')}
  >
    <Settings size={17} />{#if !collapsed}<span>Settings</span>{/if}
  </button>
  <button
    type="button"
    class="item"
    aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
    data-tip={collapsed ? 'Expand sidebar' : undefined}
    onclick={() => settings.set('sidebarCollapsed', !collapsed)}
  >
    <PanelLeft size={17} />{#if !collapsed}<span>Collapse</span>{/if}
  </button>
</nav>

<style>
  nav {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: 2px;
    width: 208px;
    padding: 12px 10px;
    border-right: 1px solid var(--border);
    background: var(--surface-2);
  }
  .collapsed {
    width: 56px;
  }
  button {
    display: flex;
    align-items: center;
    gap: 11px;
    height: 34px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--radius-md);
    background: none;
    white-space: nowrap;
  }
  .item :global(svg) {
    color: var(--text-2);
  }
  .item:hover {
    background: var(--hover);
  }
  .item[aria-current] {
    background: var(--selected);
    color: var(--selected-text);
    font-weight: 600;
  }
  .item[aria-current] :global(svg) {
    color: inherit;
  }
  .open {
    justify-content: center;
    margin-bottom: 10px;
    background: var(--accent);
    color: var(--on-accent);
    font-weight: 600;
  }
  .open:hover {
    background: var(--accent-hover);
  }
  .space {
    flex: 1;
  }
</style>
