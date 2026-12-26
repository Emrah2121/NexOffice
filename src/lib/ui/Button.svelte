<script lang="ts">
  import type { Component, Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';

  interface Props extends HTMLButtonAttributes {
    tone?: 'primary' | 'secondary' | 'ghost' | 'danger';
    icon?: Component<{ size?: number }>;
    /** Icon only: `label` becomes the accessible name and tooltip. */
    label?: string;
    children?: Snippet;
  }
  let { tone = 'secondary', icon: Icon, label, children, class: extra, ...rest }: Props = $props();
</script>

<button
  type="button"
  class={['button', tone, !children && 'icon-only', extra]}
  aria-label={children ? undefined : label}
  data-tip={children ? undefined : label}
  {...rest}
>
  {#if Icon}<Icon size={16} />{/if}
  {#if children}<span>{@render children()}</span>{/if}
</button>

<style>
  .button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 32px;
    padding: 0 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--surface);
    font-weight: 500;
    white-space: nowrap;
    transition: background var(--speed);
  }
  .button:hover {
    background: var(--hover);
  }
  .button:active {
    background: var(--pressed);
  }
  .button:disabled {
    opacity: 0.45;
    pointer-events: none;
  }
  .icon-only {
    width: 32px;
    padding: 0;
  }
  .primary {
    border-color: transparent;
    background: var(--accent);
    color: var(--on-accent);
  }
  .primary:hover,
  .primary:active {
    background: var(--accent-hover);
  }
  .primary:focus-visible {
    outline-offset: 2px;
  }
  .ghost {
    border-color: transparent;
    background: transparent;
  }
  .danger {
    color: var(--danger);
  }
  .danger:hover {
    background: var(--danger-bg);
  }
</style>
