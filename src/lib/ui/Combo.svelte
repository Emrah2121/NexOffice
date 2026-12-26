<script lang="ts">
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import Popover from './Popover.svelte';

  export interface Option {
    value: string;
    label: string;
    style?: string;
  }
  interface Props {
    label: string;
    value: string;
    options: Option[];
    width?: number;
    /** Allows values that are not in the list. */
    editable?: boolean;
    disabled?: boolean;
    onchange: (value: string) => void;
  }
  let { label, value, options, width = 120, editable = false, disabled = false, onchange }: Props = $props();
  let holder = $state<HTMLSpanElement>();
  let open = $state(false);
  let draft = $state<string | null>(null);
  let cursor = $state(-1);
  const shown = $derived(options.find((o) => o.value === value)?.label ?? value);
  const id = $props.id();

  function show() {
    if (disabled) return;
    cursor = options.findIndex((o) => o.value === value);
    open = true;
    requestAnimationFrame(() =>
      document.getElementById(`${id}-${cursor}`)?.scrollIntoView({ block: 'center' }),
    );
  }

  function commit(next: string) {
    open = false;
    draft = null;
    if (next.trim() && next !== value) onchange(next.trim());
  }

  function match(text: string) {
    return options.findIndex((o) => o.label.toLowerCase().startsWith(text.toLowerCase()));
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      if (!open) return show();
      const step = event.key === 'ArrowDown' ? 1 : -1;
      cursor = Math.max(0, Math.min(options.length - 1, cursor + step));
      draft = null;
      document.getElementById(`${id}-${cursor}`)?.scrollIntoView({ block: 'nearest' });
    } else if (event.key === 'Enter' || (event.key === ' ' && !editable && open)) {
      event.preventDefault();
      if (!open && draft === null) return show();
      const picked = options[cursor];
      commit(
        draft !== null && !(picked && match(draft) === cursor)
          ? editable
            ? draft
            : value
          : (picked?.value ?? value),
      );
    } else if (event.key === 'Escape' && open) {
      event.stopPropagation();
      open = false;
      draft = null;
    }
  }
</script>

<span bind:this={holder} class={['combo', { disabled }]} style:width="{width}px" data-tip={label}>
  <input
    role="combobox"
    aria-label={label}
    aria-expanded={open}
    aria-controls="{id}-list"
    aria-activedescendant={open && cursor >= 0 ? `${id}-${cursor}` : undefined}
    autocomplete="off"
    spellcheck="false"
    readonly={!editable}
    {disabled}
    value={draft ?? shown}
    onfocus={(e) => e.currentTarget.select()}
    onclick={() => (open ? undefined : show())}
    oninput={(e) => {
      draft = e.currentTarget.value;
      cursor = match(draft);
      open = true;
    }}
    onblur={() => {
      if (draft !== null && editable && !open) commit(draft);
      draft = null;
    }}
    {onkeydown}
  />
  <button
    type="button"
    tabindex="-1"
    aria-hidden="true"
    {disabled}
    onmousedown={(e) => e.preventDefault()}
    onclick={() => (open ? (open = false) : show())}
  >
    <ChevronDown size={12} />
  </button>
</span>
{#if open}
  <Popover anchor={holder} onclose={() => (open = false)} {label}>
    <div id="{id}-list" class="list" role="listbox" aria-label={label} style:min-width="{width - 12}px">
      {#each options as option, index (option.value)}
        <button
          class={{ cursor: index === cursor }}
          type="button"
          tabindex="-1"
          id="{id}-{index}"
          role="option"
          aria-selected={option.value === value}
          style={option.style}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => commit(option.value)}
        >
          {option.label}
        </button>
      {/each}
    </div>
  </Popover>
{/if}

<style>
  .combo {
    display: inline-flex;
    height: 26px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
  }
  .combo:hover {
    border-color: var(--border-strong);
  }
  .combo:focus-within {
    border-color: var(--focus);
  }
  .disabled {
    opacity: 0.45;
  }
  input {
    flex: 1;
    min-width: 0;
    padding: 0 0 0 8px;
    border: 0;
    outline: 0;
    background: none;
    font-size: var(--text-sm);
    text-overflow: ellipsis;
  }
  .combo > button {
    display: grid;
    place-items: center;
    width: 20px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--text-3);
  }
  .list {
    display: flex;
    flex-direction: column;
  }
  .list button {
    flex: none;
    min-height: 26px;
    padding: 3px 10px;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    font-size: var(--text-md);
    text-align: left;
    white-space: nowrap;
  }
  .list button:hover,
  .list .cursor {
    background: var(--hover);
  }
  .list [aria-selected='true'] {
    background: var(--selected);
    color: var(--selected-text);
  }
</style>
