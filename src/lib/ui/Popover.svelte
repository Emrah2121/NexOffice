<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    anchor: HTMLElement | undefined;
    onclose: () => void;
    align?: 'start' | 'end';
    label?: string;
    children: Snippet;
  }
  let { anchor, onclose, align = 'start', label, children }: Props = $props();
  let panel: HTMLDivElement;

  $effect(() => {
    const place = () => {
      if (!anchor) return;
      const a = anchor.getBoundingClientRect();
      const p = panel.getBoundingClientRect();
      const left = align === 'end' ? a.right - p.width : a.left;
      const below = a.bottom + 4;
      const top = below + p.height > innerHeight - 8 ? Math.max(8, a.top - p.height - 4) : below;
      panel.style.left = `${Math.max(8, Math.min(left, innerWidth - p.width - 8))}px`;
      panel.style.top = `${top}px`;
    };
    const outside = (event: PointerEvent) => {
      const target = event.target as Node;
      if (!panel.contains(target) && !anchor?.contains(target)) onclose();
    };
    // The top layer keeps the panel clear of clipping and stacking contexts.
    panel.showPopover?.();
    place();
    window.addEventListener('pointerdown', outside, true);
    window.addEventListener('resize', onclose);
    return () => {
      window.removeEventListener('pointerdown', outside, true);
      window.removeEventListener('resize', onclose);
    };
  });

  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.stopPropagation();
      onclose();
      anchor?.querySelector<HTMLElement>('button, input')?.focus();
    }
  }
</script>

<div
  bind:this={panel}
  class="popover"
  popover="manual"
  role="dialog"
  aria-label={label}
  tabindex="-1"
  {onkeydown}
>
  {@render children()}
</div>

<style>
  .popover {
    position: fixed;
    inset: auto;
    margin: 0;
    padding: 6px;
    border: 0;
    border-radius: var(--radius-lg);
    background: var(--surface);
    color: var(--text);
    box-shadow: var(--shadow-2);
    max-height: min(440px, 80vh);
    overflow: auto;
    outline: none;
  }
</style>
