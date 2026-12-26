<script lang="ts">
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import type { Component, Snippet } from 'svelte';
  import type { MenuEntry } from '$lib/feedback.svelte';
  import MenuList from './MenuList.svelte';
  import Popover from './Popover.svelte';

  interface Props {
    icon: Component<{ size?: number; strokeWidth?: number }>;
    label: string;
    shortcut?: string;
    /** Large buttons show the label below the icon. */
    large?: boolean;
    showLabel?: boolean;
    active?: boolean;
    disabled?: boolean;
    onclick?: () => void;
    /** Opens a menu instead of running an action. */
    menu?: () => MenuEntry[];
    /** Opens custom content. It receives a function that closes it. */
    panel?: Snippet<[() => void]>;
  }
  let {
    icon: Icon,
    label,
    shortcut,
    large = false,
    showLabel = false,
    active,
    disabled = false,
    onclick,
    menu,
    panel,
  }: Props = $props();
  let holder = $state<HTMLSpanElement>();
  let open = $state(false);
  const drops = $derived(Boolean(menu || panel));
  const close = () => (open = false);
</script>

<span bind:this={holder} class="holder">
  <button
    type="button"
    class={[
      'ribbon-button',
      large && 'large',
      (showLabel || large) && 'labelled',
      (active || open) && 'active',
    ]}
    aria-label={label}
    aria-pressed={drops ? undefined : active}
    aria-haspopup={drops ? 'true' : undefined}
    aria-expanded={drops ? open : undefined}
    data-tip={shortcut ? `${label} (${shortcut})` : label}
    {disabled}
    onmousedown={(e) => e.preventDefault()}
    onclick={() => (drops ? (open = !open) : onclick?.())}
  >
    <Icon size={large ? 20 : 16} strokeWidth={1.75} />
    {#if large}
      <span class="text">
        {label}{#if drops}<ChevronDown size={11} />{/if}
      </span>
    {:else}
      {#if showLabel}<span class="text">{label}</span>{/if}
      {#if drops}<ChevronDown size={11} />{/if}
    {/if}
  </button>
</span>
{#if open}
  <Popover anchor={holder} onclose={close} {label}>
    {#if menu}<MenuList items={menu()} onclose={close} {label} />{:else}{@render panel?.(close)}{/if}
  </Popover>
{/if}

<style>
  .holder {
    display: inline-flex;
  }
  .ribbon-button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    min-width: var(--control);
    height: var(--control);
    padding: 0 6px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text);
    white-space: nowrap;
    transition: background var(--speed);
  }
  .labelled {
    padding: 0 8px;
  }
  .large {
    flex-direction: column;
    gap: 3px;
    min-width: 54px;
    height: 60px;
    padding: 4px 8px;
  }
  .large .text {
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }
  .text {
    font-size: var(--text-sm);
  }
  .ribbon-button:hover {
    background: var(--hover);
  }
  .ribbon-button:active {
    background: var(--pressed);
  }
  .active {
    background: var(--selected);
    color: var(--selected-text);
  }
  .ribbon-button:disabled {
    opacity: 0.38;
    pointer-events: none;
  }
</style>
