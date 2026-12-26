<script lang="ts">
  import X from '@lucide/svelte/icons/x';
  import type { Snippet } from 'svelte';
  import Button from './Button.svelte';

  interface Props {
    title: string;
    width?: number;
    onclose: () => void;
    /** Runs on Enter. */
    onsubmit?: () => void;
    children: Snippet;
    footer?: Snippet;
  }
  let { title, width = 440, onclose, onsubmit, children, footer }: Props = $props();
  let dialog: HTMLDialogElement;

  $effect(() => {
    const before = document.activeElement;
    dialog.showModal?.();
    dialog.querySelector<HTMLElement>('[data-autofocus]')?.focus();
    return () => {
      // Whoever had the keyboard gets it back, unless it has already gone somewhere else.
      dialog.close?.();
      const { activeElement } = document;
      if (before instanceof HTMLElement && (!activeElement || activeElement === document.body))
        before.focus({ preventScroll: true });
    };
  });
</script>

<dialog
  bind:this={dialog}
  aria-label={title}
  style:width="{width}px"
  oncancel={(e) => {
    e.preventDefault();
    onclose();
  }}
>
  <form
    onsubmit={(e) => {
      e.preventDefault();
      onsubmit?.();
    }}
  >
    <header>
      <h2>{title}</h2>
      <Button tone="ghost" icon={X} label="Close" onclick={onclose} />
    </header>
    <div class="body">{@render children()}</div>
    {#if footer}<footer>{@render footer()}</footer>{/if}
  </form>
</dialog>

<style>
  dialog {
    max-width: calc(100vw - 32px);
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
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 12px 6px 20px;
  }
  h2 {
    font: 600 var(--text-lg) / 1.3 var(--font-display);
  }
  .body {
    padding: 6px 20px 16px;
    max-height: 70vh;
    overflow: auto;
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 12px 20px 16px;
  }
</style>
