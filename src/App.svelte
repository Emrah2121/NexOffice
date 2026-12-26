<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount } from 'svelte';
  import { app, canEdit } from '$lib/app.svelte';
  import { comboOf, findCommand, type Command } from '$lib/shortcuts';
  import { settings } from '$lib/settings.svelte';
  import { feedback } from '$lib/feedback.svelte';
  import { KIND_LABEL, type Kind } from '$lib/types';
  import Home from '$lib/shell/Home.svelte';
  import SearchPalette from '$lib/shell/SearchPalette.svelte';
  import TitleBar from '$lib/shell/TitleBar.svelte';
  import Hosts from '$lib/ui/Hosts.svelte';

  const withTab = () => app.active !== null;
  const canSave = () => app.active !== null && app.active.kind !== 'pdf';
  const canPrint = () => Boolean(app.active?.editor.preparePrint);
  const canExport = () => canPrint() && app.active?.kind !== 'pdf';
  const act = (run: (tab: NonNullable<typeof app.active>) => unknown) => () => {
    if (app.active) void run(app.active);
  };

  const base: Command[] = [
    ...(['document', 'spreadsheet', 'presentation'] as Kind[]).filter(canEdit).map((kind) => ({
      id: `new-${kind}`,
      title: `New ${KIND_LABEL[kind].toLowerCase()}`,
      group: 'File',
      shortcut: kind === 'document' ? 'Ctrl+N' : undefined,
      run: () => void app.create(kind),
    })),
    { id: 'open', title: 'Open file', group: 'File', shortcut: 'Ctrl+O', run: () => void app.openDialog() },
    {
      id: 'save',
      title: 'Save',
      group: 'File',
      shortcut: 'Ctrl+S',
      enabled: canSave,
      run: act((t) => app.save(t)),
    },
    {
      id: 'save-as',
      title: 'Save as',
      group: 'File',
      shortcut: 'Ctrl+Shift+S',
      enabled: canSave,
      run: act((t) => app.saveAs(t)),
    },
    { id: 'pdf', title: 'Export PDF', group: 'File', enabled: canExport, run: act((t) => app.exportPdf(t)) },
    {
      id: 'preview',
      title: 'Print preview',
      group: 'File',
      enabled: canExport,
      run: act((t) => app.printPreview(t)),
    },
    {
      id: 'print',
      title: 'Print',
      group: 'File',
      shortcut: 'Ctrl+P',
      enabled: canPrint,
      run: act((t) => app.print(t)),
    },
    {
      id: 'close',
      title: 'Close document',
      group: 'File',
      shortcut: 'Ctrl+W',
      enabled: withTab,
      run: act((t) => app.close(t)),
    },
    { id: 'search', title: 'Search', group: 'View', shortcut: 'Ctrl+K', run: () => (app.searchOpen = true) },
    { id: 'next', title: 'Next tab', group: 'View', shortcut: 'Ctrl+Tab', run: () => app.cycle(1) },
    {
      id: 'previous',
      title: 'Previous tab',
      group: 'View',
      shortcut: 'Ctrl+Shift+Tab',
      run: () => app.cycle(-1),
    },
    { id: 'home', title: 'Go to home', group: 'View', run: () => app.showHome('home') },
    { id: 'settings', title: 'Settings', group: 'View', run: () => app.showHome('settings') },
    {
      id: 'theme',
      title: 'Switch between light and dark',
      group: 'View',
      run: () => settings.set('theme', settings.dark ? 'light' : 'dark'),
    },
  ];
  const commands = $derived([...base, ...(app.active?.editor.commands() ?? [])]);

  // Browser keys that would reload the page or open browser tools.
  const BLOCKED = new Set([
    'F5',
    'Ctrl+R',
    'Ctrl+Shift+R',
    'F3',
    'F7',
    'Ctrl+J',
    'Ctrl+U',
    'Ctrl+G',
    'Ctrl+F',
    'Ctrl+P',
    'Ctrl+S',
  ]);

  function onkeydown(event: KeyboardEvent) {
    if (event.defaultPrevented) return;
    const combo = comboOf(event);
    const inDialog = Boolean(document.querySelector('dialog[open]'));
    const command = inDialog ? undefined : findCommand(commands, combo);
    if (command || BLOCKED.has(combo)) event.preventDefault();
    command?.run();
  }

  onMount(() => {
    void app.start();
    // Two fingers on a touchpad enlarge the document, never the whole window.
    const keepSize = (event: WheelEvent) => event.ctrlKey && event.preventDefault();
    window.addEventListener('wheel', keepSize, { passive: false });
    const stops = [
      listen<string[]>('open-files', async ({ payload }) => {
        for (const path of payload) await app.open(path);
      }),
      getCurrentWindow().onCloseRequested((event) => {
        event.preventDefault();
        void app.quit();
      }),
    ];
    return () => {
      window.removeEventListener('wheel', keepSize);
      stops.forEach((stop) => void stop.then((off) => off()));
    };
  });
</script>

<svelte:window
  {onkeydown}
  oncontextmenu={(e) => {
    // Text fields and documents keep the system menu, which offers spelling and clipboard.
    if (!(e.target as Element).closest?.('input, textarea, [contenteditable="true"]')) e.preventDefault();
  }}
  onerror={(e) => feedback.toast(`Something went wrong: ${(e as unknown as ErrorEvent).message}`, 'error')}
/>

{#if app.ready}
  <div class="app">
    <TitleBar />
    <div class="content">
      {#if app.active}
        {#key app.active.id}<app.active.View tab={app.active} />{/key}
      {:else}
        <Home />
      {/if}
    </div>
  </div>
  {#if app.busy}<div class="busy" role="status"><span></span>{app.busy}</div>{/if}
  {#if app.searchOpen}<SearchPalette {commands} />{/if}
  <Hosts />
{/if}

<style>
  .app {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .content {
    flex: 1;
    min-height: 0;
  }
  .busy {
    position: fixed;
    top: 56px;
    left: 50%;
    z-index: 85;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 16px;
    border-radius: 20px;
    background: var(--surface);
    box-shadow: var(--shadow-2);
    transform: translateX(-50%);
    animation: appear 120ms 250ms backwards;
  }
  .busy span {
    width: 14px;
    height: 14px;
    border: 2px solid var(--border-strong);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 700ms linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @keyframes appear {
    from {
      opacity: 0;
    }
  }
</style>
