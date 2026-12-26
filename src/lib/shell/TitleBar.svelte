<script lang="ts">
  import Minus from '@lucide/svelte/icons/minus';
  import Moon from '@lucide/svelte/icons/moon';
  import Plus from '@lucide/svelte/icons/plus';
  import Search from '@lucide/svelte/icons/search';
  import SettingsIcon from '@lucide/svelte/icons/settings';
  import Square from '@lucide/svelte/icons/square';
  import Copy from '@lucide/svelte/icons/copy';
  import Sun from '@lucide/svelte/icons/sun';
  import X from '@lucide/svelte/icons/x';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount } from 'svelte';
  import { app, canEdit, type Tab } from '$lib/app.svelte';
  import { feedback, type MenuEntry } from '$lib/feedback.svelte';
  import { ipc } from '$lib/ipc';
  import { settings } from '$lib/settings.svelte';
  import { KIND_LABEL, type Kind } from '$lib/types';
  import MenuList from '$lib/ui/MenuList.svelte';
  import Popover from '$lib/ui/Popover.svelte';
  import { KIND_COLOR, KIND_ICON } from './kinds';
  import Logo from './Logo.svelte';

  const window = getCurrentWindow();
  let maximized = $state(false);
  let newHolder = $state<HTMLSpanElement>();
  let newOpen = $state(false);

  onMount(() => {
    const update = async () => (maximized = await window.isMaximized());
    void update();
    const stop = window.onResized(() => void update());
    return () => void stop.then((off) => off());
  });

  const newItems = (): MenuEntry[] => [
    ...(['document', 'spreadsheet', 'presentation'] as Kind[]).filter(canEdit).map((kind) => ({
      label: `New ${KIND_LABEL[kind].toLowerCase()}`,
      icon: KIND_ICON[kind],
      run: () => void app.create(kind),
    })),
    'separator',
    { label: 'Open file…', shortcut: 'Ctrl+O', run: () => void app.openDialog() },
  ];

  function tabMenu(event: MouseEvent, tab: Tab) {
    feedback.openMenu(event, [
      { label: 'Save', shortcut: 'Ctrl+S', disabled: tab.kind === 'pdf', run: () => void app.save(tab) },
      {
        label: 'Show in folder',
        disabled: !tab.path,
        run: () => void ipc.revealFile(tab.path ?? '').catch((e) => app.fail(e)),
      },
      'separator',
      { label: 'Close', shortcut: 'Ctrl+W', run: () => void app.close(tab) },
      {
        label: 'Close others',
        disabled: app.tabs.length < 2,
        run: async () => {
          for (const other of app.tabs.filter((t) => t !== tab)) if (!(await app.close(other))) break;
        },
      },
    ]);
  }
</script>

<header class="bar" data-tauri-drag-region>
  <div class="tabs" role="tablist" aria-label="Open documents">
    <button
      type="button"
      role="tab"
      class="tab home"
      aria-selected={!app.activeId}
      onclick={() => (app.activeId = null)}
    >
      <Logo />
      <span>NexOffice</span>
    </button>
    {#each app.tabs as tab (tab.id)}
      {const Icon = $derived(KIND_ICON[tab.kind])}
      <div class={['tab document', { selected: tab.id === app.activeId }]}>
        <button
          type="button"
          role="tab"
          class="tab-main"
          aria-selected={tab.id === app.activeId}
          data-tip={tab.path ?? tab.name}
          onclick={() => app.activate(tab.id)}
          onauxclick={(e) => e.button === 1 && void app.close(tab)}
          oncontextmenu={(e) => tabMenu(e, tab)}
        >
          <span class="kind" style:color={KIND_COLOR[tab.kind]}><Icon size={15} /></span>
          <span class="name">{tab.name}</span>
          {#if tab.dirty}<span class="dot" role="img" aria-label="Unsaved changes"></span>{/if}
        </button>
        <button type="button" class="close" aria-label="Close {tab.name}" onclick={() => void app.close(tab)}>
          <X size={13} />
        </button>
      </div>
    {/each}
    <span bind:this={newHolder}>
      <button
        type="button"
        class="tool"
        aria-label="New or open"
        data-tip="New or open"
        aria-expanded={newOpen}
        onclick={() => (newOpen = !newOpen)}
      >
        <Plus size={16} />
      </button>
    </span>
    {#if newOpen}
      <Popover anchor={newHolder} onclose={() => (newOpen = false)} label="New or open">
        <MenuList items={newItems()} onclose={() => (newOpen = false)} />
      </Popover>
    {/if}
  </div>
  <div class="space" data-tauri-drag-region></div>
  <button type="button" class="search" onclick={() => (app.searchOpen = true)}>
    <Search size={14} /><span>Search</span><kbd>Ctrl+K</kbd>
  </button>
  <button
    type="button"
    class="tool"
    aria-label={settings.dark ? 'Use light theme' : 'Use dark theme'}
    data-tip={settings.dark ? 'Use light theme' : 'Use dark theme'}
    onclick={() => settings.set('theme', settings.dark ? 'light' : 'dark')}
  >
    {#if settings.dark}<Sun size={16} />{:else}<Moon size={16} />{/if}
  </button>
  <button
    type="button"
    class="tool"
    aria-label="Settings"
    data-tip="Settings"
    onclick={() => app.showHome('settings')}
  >
    <SettingsIcon size={16} />
  </button>
  <div class="window">
    <button type="button" aria-label="Minimise" onclick={() => void window.minimize()}>
      <Minus size={16} />
    </button>
    <button
      type="button"
      aria-label={maximized ? 'Restore' : 'Maximise'}
      onclick={() => void window.toggleMaximize()}
    >
      {#if maximized}<Copy size={13} />{:else}<Square size={13} />{/if}
    </button>
    <button type="button" class="exit" aria-label="Close NexOffice" onclick={() => void app.quit()}>
      <X size={17} />
    </button>
  </div>
</header>

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 42px;
    padding-left: 8px;
    background: var(--bg-chrome);
  }
  .tabs {
    display: flex;
    align-items: center;
    gap: 3px;
    min-width: 0;
    flex: 0 1 auto;
  }
  .tab {
    display: flex;
    align-items: center;
    height: 32px;
    border: 0;
    border-radius: var(--radius-md);
    background: none;
  }
  .home {
    flex: none;
    gap: 8px;
    padding: 0 12px 0 8px;
    font-weight: 600;
  }
  .tab:hover {
    background: var(--hover);
  }
  .home[aria-selected='true'],
  .selected,
  .selected:hover {
    background: var(--surface);
    box-shadow: var(--shadow-1);
  }
  .document {
    flex: 0 1 200px;
    min-width: 72px;
    padding-right: 4px;
  }
  .tab-main {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 7px;
    min-width: 0;
    height: 100%;
    padding: 0 2px 0 10px;
    border: 0;
    border-radius: inherit;
    background: none;
    text-align: left;
  }
  .kind {
    display: flex;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dot {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
  }
  .close {
    display: grid;
    place-items: center;
    flex: none;
    width: 20px;
    height: 20px;
    padding: 0;
    border: 0;
    border-radius: 4px;
    background: none;
    color: var(--text-3);
  }
  .close:hover {
    background: var(--pressed);
    color: var(--text);
  }
  .space {
    flex: 1;
    align-self: stretch;
    min-width: 40px;
  }
  .tool {
    display: grid;
    place-items: center;
    flex: none;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-md);
    background: none;
    color: var(--text-2);
  }
  .tool:hover {
    background: var(--hover);
  }
  .search {
    display: flex;
    flex: 0 1 230px;
    align-items: center;
    gap: 8px;
    min-width: 34px;
    height: 28px;
    margin-right: 4px;
    padding: 0 10px;
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--surface);
    color: var(--text-3);
    font-size: var(--text-sm);
  }
  .search:hover {
    border-color: var(--border-strong);
  }
  .search :global(svg) {
    flex: none;
  }
  .search kbd {
    margin-left: auto;
    font: inherit;
    font-size: var(--text-xs);
  }
  .window {
    display: flex;
    align-self: stretch;
    margin-left: 6px;
  }
  .window button {
    display: grid;
    place-items: center;
    width: 44px;
    border: 0;
    background: none;
    color: var(--text-2);
  }
  .window button:hover {
    background: var(--hover);
  }
  .window .exit:hover {
    background: #c42b1c;
    color: #fff;
  }
</style>
