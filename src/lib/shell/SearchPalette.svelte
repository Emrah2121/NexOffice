<script lang="ts">
  import LayoutTemplate from '@lucide/svelte/icons/layout-template';
  import Search from '@lucide/svelte/icons/search';
  import Zap from '@lucide/svelte/icons/zap';
  import type { Component } from 'svelte';
  import { app, canEdit } from '$lib/app.svelte';
  import { folderOf } from '$lib/format';
  import { score, type Command } from '$lib/shortcuts';
  import { TEMPLATES } from '$lib/templates';
  import { KIND_ICON } from './kinds';

  interface Result {
    id: string;
    title: string;
    detail: string;
    icon: Component<{ size?: number }>;
    run: () => void;
    rank: number;
  }
  let { commands }: { commands: Command[] } = $props();
  let dialog: HTMLDialogElement;
  let query = $state('');
  let cursor = $state(0);

  const results = $derived.by<Result[]>(() => {
    const q = query.trim();
    const rank = (text: string, boost: number) => (q ? score(text, q) && score(text, q) + boost : boost);
    const all: Result[] = [
      ...app.tabs.map((t) => ({
        id: `tab-${t.id}`,
        title: t.name,
        detail: 'Open now',
        icon: KIND_ICON[t.kind],
        run: () => app.activate(t.id),
        rank: rank(t.name, 3),
      })),
      ...app.recent.map((f) => ({
        id: `file-${f.path}`,
        title: f.name,
        detail: folderOf(f.path),
        icon: KIND_ICON[f.kind],
        run: () => void app.open(f.path),
        rank: rank(f.name, 2),
      })),
      ...commands
        .filter((c) => c.enabled?.() ?? true)
        .map((c) => ({
          id: `command-${c.id}`,
          title: c.title,
          detail: c.shortcut ? `${c.group}, ${c.shortcut}` : c.group,
          icon: Zap,
          run: c.run,
          rank: rank(`${c.title} ${c.group}`, 1),
        })),
      ...TEMPLATES.filter((t) => canEdit(t.kind)).map((t) => ({
        id: `template-${t.id}`,
        title: `${t.name} template`,
        detail: t.description,
        icon: LayoutTemplate,
        run: () => void app.create(t.kind, t.id),
        rank: rank(`${t.name} template`, 0.5),
      })),
    ];
    return all
      .filter((r) => r.rank > 0)
      .sort((a, b) => b.rank - a.rank)
      .slice(0, 12);
  });

  $effect(() => dialog.showModal?.());

  function close() {
    app.searchOpen = false;
  }

  function choose(result: Result | undefined) {
    if (!result) return;
    close();
    result.run();
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      const step = event.key === 'ArrowDown' ? 1 : -1;
      cursor = (cursor + step + results.length) % Math.max(1, results.length);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      choose(results[cursor]);
    }
  }
</script>

<dialog
  bind:this={dialog}
  aria-label="Search"
  oncancel={(e) => {
    e.preventDefault();
    close();
  }}
  onpointerdown={(e) => e.target === dialog && close()}
>
  <div class="box">
    <div class="field">
      <Search size={18} />
      <input
        aria-label="Search files, commands and templates"
        placeholder="Search files, commands and templates"
        role="combobox"
        aria-expanded="true"
        aria-controls="search-results"
        aria-activedescendant={results[cursor] ? `result-${cursor}` : undefined}
        spellcheck="false"
        bind:value={query}
        oninput={() => (cursor = 0)}
        {onkeydown}
      />
    </div>
    <div id="search-results" role="listbox" aria-label="Results">
      {#each results as result, index (result.id)}
        <button
          type="button"
          role="option"
          id="result-{index}"
          tabindex="-1"
          aria-selected={index === cursor}
          onpointermove={() => (cursor = index)}
          onclick={() => choose(result)}
        >
          <result.icon size={16} />
          <span class="title">{result.title}</span>
          <span class="detail">{result.detail}</span>
        </button>
      {:else}
        <p>Nothing matches “{query}”.</p>
      {/each}
    </div>
  </div>
</dialog>

<style>
  dialog {
    width: min(620px, calc(100vw - 40px));
    margin: 72px auto auto;
    padding: 0;
    border: 0;
    border-radius: 12px;
    background: var(--surface);
    color: var(--text);
    box-shadow: var(--shadow-3);
  }
  dialog::backdrop {
    background: var(--backdrop);
  }
  .field {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 18px;
    border-bottom: 1px solid var(--border);
    color: var(--text-3);
  }
  input {
    flex: 1;
    height: 50px;
    border: 0;
    outline: 0;
    background: none;
    color: var(--text);
    font-size: var(--text-lg);
  }
  [role='listbox'] {
    max-height: 440px;
    padding: 6px;
    overflow: auto;
  }
  button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    height: 36px;
    padding: 0 12px;
    border: 0;
    border-radius: var(--radius-md);
    background: none;
    text-align: left;
  }
  button :global(svg) {
    flex: none;
    color: var(--text-3);
  }
  [aria-selected='true'] {
    background: var(--selected);
  }
  .title {
    flex: none;
    max-width: 60%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .detail {
    margin-left: auto;
    overflow: hidden;
    color: var(--text-3);
    font-size: var(--text-sm);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  p {
    padding: 24px;
    color: var(--text-3);
    text-align: center;
  }
</style>
