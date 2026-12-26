<script lang="ts">
  interface Props {
    vertical?: boolean;
    value: number;
    /** Size of the visible part. */
    view: number;
    /** Size of everything. */
    total: number;
    onchange: (value: number) => void;
  }
  let { vertical = false, value, view, total, onchange }: Props = $props();
  let track = $state(0);
  // The range grows while scrolling past the used part.
  const range = $derived(Math.max(total, value + view * 1.1));
  const thumb = $derived(Math.max(28, Math.min(track, (view / range) * track)));
  const place = $derived((value / Math.max(1, range - view)) * (track - thumb));

  function press(event: PointerEvent) {
    const element = event.currentTarget as HTMLElement;
    const box = element.getBoundingClientRect();
    const at = vertical ? event.clientY - box.top : event.clientX - box.left;
    event.preventDefault();
    if (at < place || at > place + thumb) {
      onchange(value + (at < place ? -view : view) * 0.9);
      return;
    }
    const start = vertical ? event.clientY : event.clientX;
    const from = value;
    // The range stays fixed during a drag, so the thumb follows the pointer.
    const per = (range - view) / Math.max(1, track - thumb);
    element.setPointerCapture(event.pointerId);
    const move = (e: PointerEvent) => onchange(from + ((vertical ? e.clientY : e.clientX) - start) * per);
    element.addEventListener('pointermove', move);
    element.addEventListener('lostpointercapture', () => element.removeEventListener('pointermove', move), {
      once: true,
    });
  }
</script>

<!-- The arrow keys, Page Up and Page Down scroll the sheet from the keyboard. -->
{#if vertical}
  <div class="bar vertical" aria-hidden="true" bind:clientHeight={track} onpointerdown={press}>
    <div class="thumb" style:top="{place}px" style:height="{thumb}px"></div>
  </div>
{:else}
  <div class="bar" aria-hidden="true" bind:clientWidth={track} onpointerdown={press}>
    <div class="thumb" style:left="{place}px" style:width="{thumb}px"></div>
  </div>
{/if}

<style>
  .bar {
    position: relative;
    height: 14px;
    background: var(--surface-2);
    touch-action: none;
  }
  .vertical {
    width: 14px;
    height: 100%;
  }
  .thumb {
    position: absolute;
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
    border: 3px solid transparent;
    border-radius: 8px;
    background: var(--scroll) content-box;
  }
  .bar:hover .thumb {
    background-color: var(--text-3);
  }
</style>
