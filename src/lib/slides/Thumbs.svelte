<script lang="ts">
  import EyeOff from '@lucide/svelte/icons/eye-off';
  import { feedback, type MenuEntry } from '$lib/feedback.svelte';
  import type { SlidesEditor } from './editor.svelte';
  import SlideView from './SlideView.svelte';

  let { editor }: { editor: SlidesEditor } = $props();
  const WIDTH = 150;
  const scale = $derived(WIDTH / editor.deck.width);
  const height = $derived(Math.round(editor.deck.height * scale));
  const step = $derived(height + 14);
  let list: HTMLDivElement;
  let top = $state(0);
  let room = $state(600);
  /** While a slide is dragged: where it comes from and the gap it would go to. */
  let drag = $state<{ from: number; to: number } | null>(null);

  // Only thumbnails near the visible part are drawn. Long presentations stay light.
  const near = (i: number) => (i + 1) * step > top - room && i * step < top + room * 2;

  $effect(() => {
    const at = editor.index * step;
    if (at < list.scrollTop) list.scrollTop = at;
    else if (at + step + 8 > list.scrollTop + list.clientHeight)
      list.scrollTop = at + step + 8 - list.clientHeight;
  });

  function press(event: PointerEvent, index: number) {
    if (event.button) return;
    editor.go(index);
    const start = event.clientY;
    const target = event.currentTarget as HTMLElement;
    const move = (e: PointerEvent) => {
      if (!drag && Math.abs(e.clientY - start) < 5) return;
      target.setPointerCapture(e.pointerId);
      const y = e.clientY - list.getBoundingClientRect().top + list.scrollTop;
      drag = { from: index, to: Math.min(editor.slides.length, Math.max(0, Math.round(y / step))) };
    };
    const end = (e: PointerEvent) => {
      target.removeEventListener('pointermove', move);
      target.removeEventListener('pointerup', end);
      target.removeEventListener('pointercancel', end);
      if (drag && e.type === 'pointerup') editor.moveSlide(index, drag.to > index ? drag.to - 1 : drag.to);
      drag = null;
    };
    target.addEventListener('pointermove', move);
    target.addEventListener('pointerup', end);
    target.addEventListener('pointercancel', end);
  }

  const menu = (index: number): MenuEntry[] => [
    { label: 'New slide', shortcut: 'Ctrl+M', run: () => editor.addSlide() },
    { label: 'Duplicate', shortcut: 'Ctrl+D', run: () => editor.duplicateSlide() },
    'separator',
    { label: 'Move up', disabled: !index, run: () => editor.moveSlide(index, index - 1) },
    {
      label: 'Move down',
      disabled: index === editor.slides.length - 1,
      run: () => editor.moveSlide(index, index + 1),
    },
    { label: 'Hide in slide show', checked: editor.slide?.hidden, run: editor.toggleHidden },
    'separator',
    { label: 'Delete', shortcut: 'Del', danger: true, run: () => editor.deleteSlide() },
  ];

  function onkeydown(event: KeyboardEvent) {
    const { index } = editor;
    const step = { ArrowDown: 1, ArrowRight: 1, PageDown: 1, ArrowUp: -1, ArrowLeft: -1, PageUp: -1 }[
      event.key
    ];
    if (step && event.ctrlKey) editor.moveSlide(index, index + step);
    else if (step) editor.go(index + step);
    else if (event.key === 'Home') editor.go(0);
    else if (event.key === 'End') editor.go(editor.slides.length - 1);
    else if (event.key === 'Delete' || event.key === 'Backspace') editor.deleteSlide();
    else if (event.key === 'Enter') editor.addSlide();
    else if (event.ctrlKey && event.code === 'KeyD') editor.duplicateSlide();
    else if (event.ctrlKey && event.code === 'KeyZ') editor.undo();
    else if (event.ctrlKey && event.code === 'KeyY') editor.redo();
    else return;
    event.preventDefault();
    requestAnimationFrame(() => list.querySelector<HTMLElement>('[aria-selected=true]')?.focus());
  }
</script>

<div
  bind:this={list}
  class="list"
  role="listbox"
  aria-label="Slides"
  tabindex="-1"
  {onkeydown}
  bind:clientHeight={room}
  onscroll={() => (top = list.scrollTop)}
>
  {#each editor.slides as slide, i (slide.key)}
    <div
      class={['item', { current: i === editor.index, hidden: slide.hidden, moving: drag?.from === i }]}
      style:height="{step}px"
      role="option"
      aria-selected={i === editor.index}
      aria-label="Slide {i + 1}{slide.hidden ? ', hidden' : ''}"
      tabindex={i === editor.index ? 0 : -1}
      onpointerdown={(e) => press(e, i)}
      oncontextmenu={(e) => {
        editor.go(i);
        feedback.openMenu(e, menu(i));
      }}
    >
      <span class="number">
        {i + 1}{#if slide.hidden}<EyeOff size={12} />{/if}
      </span>
      <div class="thumb" style:width="{WIDTH}px" style:height="{height}px">
        {#if near(i)}
          <div class="scale" style:transform="scale({scale})" inert>
            <SlideView deck={editor.view} {slide} number={i + 1} doc={editor.doc} />
          </div>
        {/if}
      </div>
    </div>
  {/each}
  {#if drag && drag.to !== drag.from && drag.to !== drag.from + 1}
    <div class="gap" style:top="{drag.to * step + 1}px"></div>
  {/if}
</div>

<style>
  .list {
    position: relative;
    flex: none;
    width: 208px;
    padding: 8px 0;
    overflow: hidden auto;
    border-right: 1px solid var(--border);
    background: var(--surface-2);
  }
  .item {
    position: relative;
    display: flex;
    align-items: flex-start;
    gap: 6px;
    padding: 0 8px 0 0;
    outline: none;
    touch-action: none;
  }
  .number {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 4px;
    width: 26px;
    color: var(--text-3);
    font-size: var(--text-sm);
  }
  .thumb {
    position: relative;
    overflow: hidden;
    border-radius: 3px;
    background: #fff;
    box-shadow: 0 0 0 1px var(--border-strong);
  }
  .scale {
    width: max-content;
    transform-origin: 0 0;
    pointer-events: none;
  }
  .item:hover .thumb {
    box-shadow: 0 0 0 2px var(--border-strong);
  }
  .current .thumb,
  .current:hover .thumb {
    box-shadow: 0 0 0 2px var(--slides);
  }
  .current .number {
    color: var(--slides);
    font-weight: 600;
  }
  .item:focus-visible .thumb {
    box-shadow:
      0 0 0 2px var(--surface-2),
      0 0 0 4px var(--focus);
  }
  .hidden .scale,
  .moving .thumb {
    opacity: 0.45;
  }
  .gap {
    position: absolute;
    right: 10px;
    left: 30px;
    height: 3px;
    border-radius: 2px;
    background: var(--slides);
    pointer-events: none;
  }
</style>
