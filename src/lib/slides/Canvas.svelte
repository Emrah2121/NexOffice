<script lang="ts">
  import { feedback, type MenuEntry } from '$lib/feedback.svelte';
  import { app } from '$lib/app.svelte';
  import { nextZoom, zoomAround } from '$lib/ui/zoom';
  import { hasText } from './text';
  import type { SlidesEditor } from './editor.svelte';
  import { between, bounds, ends, resize, snap, union, type Box } from './geometry';
  import { promptOf } from './layouts';
  import { isLine } from './shapes';
  import SlideView from './SlideView.svelte';
  import TextEditor from './TextEditor.svelte';
  import type { Obj } from './types';

  let { editor }: { editor: SlidesEditor } = $props();
  let scroller: HTMLDivElement;
  let sheet = $state<HTMLDivElement>();
  let width = $state(800);
  let height = $state(500);
  let guides = $state<{ x: number | null; y: number | null }>({ x: null, y: null });
  /** The frame drawn while selecting or inserting. */
  let band = $state<(Box & { flipH?: boolean; flipV?: boolean }) | null>(null);

  const fit = $derived(
    Math.max(0.1, Math.min((width - 56) / editor.deck.width, (height - 56) / editor.deck.height)),
  );
  /** Screen pixels for one point. */
  const k = $derived(editor.zoom === null ? fit : (editor.zoom * 96) / 72);
  const slide = $derived(editor.slide);
  const layout = $derived(slide && editor.deck.layouts[slide.layout]);
  const single = $derived(editor.object);
  const prompts = $derived(
    slide && layout
      ? slide.objects
          .filter((o) => editor.text?.id !== o.id)
          .map((o) => ({ o, text: promptOf(layout, o) }))
          .filter((p) => p.text)
      : [],
  );
  const SIDES: [number, number, string][] = [
    [-1, -1, 'top left'],
    [0, -1, 'top'],
    [1, -1, 'top right'],
    [1, 0, 'right'],
    [1, 1, 'bottom right'],
    [0, 1, 'bottom'],
    [-1, 1, 'bottom left'],
    [-1, 0, 'left'],
  ];

  export const focus = () => scroller.focus({ preventScroll: true });
  export const currentZoom = () => (k * 72) / 96;

  const point = (e: PointerEvent | MouseEvent): [number, number] => {
    const box = sheet!.getBoundingClientRect();
    return [(e.clientX - box.left) / k, (e.clientY - box.top) / k];
  };

  /** Follows the pointer until it is released. Escape gives up. */
  function follow(
    event: PointerEvent,
    move: (dx: number, dy: number, e: PointerEvent) => void,
    done: (moved: boolean, cancelled: boolean) => void,
  ) {
    const [x, y] = [event.clientX, event.clientY];
    let moved = false;
    const onmove = (e: PointerEvent) => {
      if (!moved && Math.hypot(e.clientX - x, e.clientY - y) < 4) return;
      moved = true;
      move((e.clientX - x) / k, (e.clientY - y) / k, e);
    };
    const stop = (cancelled: boolean) => {
      window.removeEventListener('pointermove', onmove);
      window.removeEventListener('pointerup', onup);
      window.removeEventListener('pointercancel', oncancel);
      window.removeEventListener('keydown', onkey, true);
      guides = { x: null, y: null };
      band = null;
      done(moved, cancelled);
    };
    const onup = () => stop(false);
    const oncancel = () => stop(true);
    const onkey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      e.preventDefault();
      e.stopPropagation();
      stop(true);
    };
    window.addEventListener('pointermove', onmove);
    window.addEventListener('pointerup', onup);
    window.addEventListener('pointercancel', oncancel);
    window.addEventListener('keydown', onkey, true);
  }

  let gesture = 0;
  /** Applies a drag to the objects as they were at its start. */
  function drag(
    event: PointerEvent,
    change: (o: Obj, dx: number, dy: number, e: PointerEvent) => Partial<Obj>,
    done?: (moved: boolean) => void,
    adjust = (dx: number, dy: number, _: PointerEvent): [number, number] => [dx, dy],
  ) {
    const start = editor.objects;
    const merge = `drag-${++gesture}`;
    let changed = false;
    follow(
      event,
      (dx, dy, e) => {
        const [x, y] = adjust(dx, dy, e);
        changed = true;
        editor.update((o) => {
          const old = start.find((s) => s.id === o.id);
          return old ? { ...old, ...change(old, x, y, e) } : o;
        }, merge);
      },
      (moved, cancelled) => {
        if (cancelled && changed) editor.undo();
        done?.(moved && !cancelled);
      },
    );
  }

  function moveObjects(event: PointerEvent, done: (moved: boolean) => void) {
    const box = union(editor.objects.map(bounds));
    const others: Box[] = [
      { x: 0, y: 0, w: editor.deck.width, h: editor.deck.height },
      ...(slide?.objects.filter((o) => !editor.selected.includes(o.id)).map(bounds) ?? []),
    ];
    drag(
      event,
      (o, dx, dy) => ({ x: round(o.x + dx), y: round(o.y + dy) }),
      done,
      (dx, dy, e) => {
        if (e.shiftKey) [dx, dy] = Math.abs(dx) > Math.abs(dy) ? [dx, 0] : [0, dy];
        if (e.altKey) {
          guides = { x: null, y: null };
          return [dx, dy];
        }
        const pull = snap({ ...box, x: box.x + dx, y: box.y + dy }, others, 6 / k);
        guides = { x: pull.x, y: pull.y };
        return [dx + pull.dx, dy + pull.dy];
      },
    );
  }

  function press(event: PointerEvent) {
    const target = event.target as HTMLElement;
    const link = event.ctrlKey && event.button === 0 && target.closest<HTMLElement>('a[href], [data-link]');
    if (link) {
      event.preventDefault();
      void app.openLink(link.dataset.link ?? link.getAttribute('href') ?? '');
      return;
    }
    if (target.closest('.ProseMirror')) return;
    if (event.button === 1) return;
    const id = Number(target.closest<HTMLElement>('[data-object]')?.dataset.object);
    if (event.button === 2) {
      if (id && !editor.selected.includes(id)) editor.select([id]);
      if (!id) editor.select([]);
      focus();
      return;
    }
    event.preventDefault();
    focus();
    if (editor.tool) {
      draw(event, editor.tool);
      return;
    }
    if (!id) {
      select(event);
      return;
    }
    if (event.shiftKey || event.ctrlKey) {
      editor.toggle(id);
      return;
    }
    const again = editor.selected.length === 1 && editor.selected[0] === id;
    if (!editor.selected.includes(id)) editor.select([id]);
    else if (editor.text) editor.endText();
    const object = slide?.objects.find((o) => o.id === id);
    const empty = object?.placeholder && !hasText(object.text);
    moveObjects(event, (moved) => {
      if (moved) return;
      if (!again) editor.select([id]);
      // A second click, or the first one on an empty box, starts typing.
      if (again || empty) typeAt(id, event);
    });
  }

  function typeAt(id: number, event?: MouseEvent) {
    editor.startText(id);
    if (!event) return;
    const { clientX: left, clientY: top } = event;
    requestAnimationFrame(() => {
      const session = editor.text;
      const at = session?.view?.posAtCoords({ left, top });
      if (session && at) session.at(at.pos);
    });
  }

  function select(event: PointerEvent) {
    const [x, y] = point(event);
    const before = event.shiftKey || event.ctrlKey ? editor.selected : [];
    editor.select(before);
    follow(
      event,
      (dx, dy) => {
        band = between(x, y, x + dx, y + dy);
        const inside = (o: Obj) => {
          const b = bounds(o);
          return (
            b.x >= band!.x &&
            b.y >= band!.y &&
            b.x + b.w <= band!.x + band!.w &&
            b.y + b.h <= band!.y + band!.h
          );
        };
        const hit = slide?.objects.filter(inside).map((o) => o.id) ?? [];
        editor.select([...new Set([...before, ...hit])]);
      },
      () => undefined,
    );
  }

  function draw(event: PointerEvent, tool: string) {
    const [x, y] = point(event);
    const line = tool === 'line' || tool === 'arrow' || tool === 'doubleArrow';
    let place: ReturnType<typeof between> | null = null;
    follow(
      event,
      (dx, dy, e) => {
        if (e.shiftKey && line) {
          const angle = (Math.round(Math.atan2(dy, dx) / (Math.PI / 4)) * Math.PI) / 4;
          const length = Math.hypot(dx, dy);
          [dx, dy] = [length * Math.cos(angle), length * Math.sin(angle)];
        } else if (e.shiftKey) {
          const size = Math.max(Math.abs(dx), Math.abs(dy));
          [dx, dy] = [Math.sign(dx) * size, Math.sign(dy) * size];
        }
        place = between(x, y, x + dx, y + dy);
        band = place;
      },
      (moved, cancelled) => {
        if (cancelled) {
          editor.tool = null;
          return;
        }
        // Dragging right to left must not mirror a shape, only a line.
        const plain = place && (line ? place : { x: place.x, y: place.y, w: place.w, h: place.h });
        const size = line ? [160, 0] : tool === 'text' ? [240, 30] : [140, 100];
        editor.insert(tool, moved && plain ? plain : { x, y, w: size[0], h: size[1] });
        if (!editor.text) focus();
      },
    );
  }

  function handle(event: PointerEvent, side: [number, number]) {
    event.preventDefault();
    event.stopPropagation();
    if (editor.text) editor.endText();
    drag(event, (o, dx, dy, e) => resize(o, side, dx, dy, o.kind === 'image' ? !e.shiftKey : e.shiftKey));
  }

  function rotate(event: PointerEvent) {
    event.preventDefault();
    event.stopPropagation();
    if (editor.text) editor.endText();
    drag(event, (o, _dx, _dy, e) => {
      const [x, y] = point(e);
      const angle = (Math.atan2(x - o.x - o.w / 2, o.y + o.h / 2 - y) * 180) / Math.PI;
      const step = e.shiftKey ? 15 : 1;
      let rotation = (Math.round(angle / step) * step + 360) % 360;
      for (const right of [0, 90, 180, 270, 360]) if (Math.abs(rotation - right) < 3) rotation = right % 360;
      return { rotation };
    });
  }

  function moveEnd(event: PointerEvent, which: 0 | 1) {
    event.preventDefault();
    event.stopPropagation();
    drag(event, (o, dx, dy, e) => {
      const p = ends(o);
      const at = which * 2;
      p[at] += dx;
      p[at + 1] += dy;
      if (e.shiftKey) {
        // Keeps the line level or upright.
        const other = 2 - at;
        if (Math.abs(p[at] - p[other]) > Math.abs(p[at + 1] - p[other + 1])) p[at + 1] = p[other + 1];
        else p[at] = p[other];
      }
      return between(...p);
    });
  }

  const round = (v: number) => Math.round(v * 100) / 100;
  /** The resize cursor that fits a side of a turned object. */
  const cursor = (side: [number, number], rotation: number) => {
    const angle = (Math.atan2(side[1], side[0]) * 180) / Math.PI + rotation;
    return ['ew', 'nwse', 'ns', 'nesw'][((Math.round(angle / 45) % 4) + 4) % 4] + '-resize';
  };

  function onkeydown(event: KeyboardEvent) {
    if (event.target !== scroller) return;
    const { key, ctrlKey: ctrl, shiftKey: shift } = event;
    const arrows: Record<string, [number, number]> = {
      ArrowLeft: [-1, 0],
      ArrowRight: [1, 0],
      ArrowUp: [0, -1],
      ArrowDown: [0, 1],
    };
    const arrow = arrows[key];
    const code = ctrl ? event.code : '';
    if (arrow && editor.selected.length) {
      const by = ctrl ? 1 : 6;
      editor.move(arrow[0] * by, arrow[1] * by, `nudge-${editor.selected.join()}`);
    } else if (key === 'PageDown' || key === 'PageUp' || arrow) {
      const forward = key === 'PageDown' || key === 'ArrowDown' || key === 'ArrowRight';
      editor.go(editor.index + (forward ? 1 : -1));
    } else if (key === 'Delete' || key === 'Backspace') editor.remove();
    else if (key === 'Escape') {
      if (editor.tool) editor.tool = null;
      else editor.select([]);
    } else if (key === 'Tab' && !ctrl && slide?.objects.length) editor.cycle(shift ? -1 : 1);
    else if ((key === 'Enter' || key === 'F2') && editor.tool) editor.insertInMiddle(editor.tool);
    else if ((key === 'Enter' || key === 'F2') && single) editor.startText(single.id);
    else if (code === 'KeyA') editor.selectAll();
    else if (code === 'KeyD') {
      if (editor.selected.length) editor.duplicate();
      else editor.duplicateSlide();
    } else if (code === 'KeyZ' && !shift) editor.undo();
    else if (code === 'KeyY' || code === 'KeyZ') editor.redo();
    else if (code === 'KeyB') editor.flip('bold');
    else if (code === 'KeyI') editor.flip('italic');
    else if (code === 'KeyU') editor.flip('underline');
    else if (code === 'KeyL') editor.setAlign('left');
    else if (code === 'KeyE') editor.setAlign('center');
    else if (code === 'KeyR') editor.setAlign('right');
    else if (code === 'KeyJ') editor.setAlign('justify');
    else if (code === 'BracketRight') editor.order(shift ? 'front' : 'forward');
    else if (code === 'BracketLeft') editor.order(shift ? 'back' : 'backward');
    else if (key.length === 1 && key !== ' ' && !ctrl && !event.altKey && editor.canType(single)) {
      // Typing over a selected box replaces its text.
      editor.startText(single.id, true);
      requestAnimationFrame(() => editor.text?.insert(key));
    } else return;
    event.preventDefault();
  }

  /** Copying inside a text is up to the text. */
  const outside = (event: ClipboardEvent) =>
    !(event.target as Element).closest?.('.ProseMirror, input, textarea');

  function onpaste(event: ClipboardEvent) {
    const data = event.clipboardData;
    if (!data || !outside(event)) return;
    event.preventDefault();
    void editor.paste({
      html: data.getData('text/html'),
      text: data.getData('text/plain'),
      image: [...data.files].find((f) => f.type.startsWith('image/')) ?? null,
    });
  }

  function oncopy(event: ClipboardEvent) {
    if (!outside(event) || !editor.copy(event.clipboardData)) return;
    event.preventDefault();
    if (event.type === 'cut') editor.remove();
  }

  const menu = (): MenuEntry[] => {
    const some = editor.selected.length > 0;
    const act = (command: string) => () => {
      focus();
      document.execCommand(command);
    };
    return [
      { label: 'Cut', shortcut: 'Ctrl+X', disabled: !some, run: act('cut') },
      { label: 'Copy', shortcut: 'Ctrl+C', disabled: !some, run: act('copy') },
      { label: 'Paste', shortcut: 'Ctrl+V', run: () => void editor.pasteFromSystem() },
      { label: 'Duplicate', shortcut: 'Ctrl+D', disabled: !some, run: () => editor.duplicate() },
      'separator',
      { label: 'Edit text', disabled: !editor.canType(single), run: () => single && typeAt(single.id) },
      { label: 'Bring to front', disabled: !some, run: () => editor.order('front') },
      { label: 'Send to back', disabled: !some, run: () => editor.order('back') },
      'separator',
      { label: 'Delete', shortcut: 'Del', disabled: !some, danger: true, run: () => editor.remove() },
    ];
  };
</script>

{#snippet typing()}
  {#if editor.text}
    {#key editor.text}<TextEditor session={editor.text} />{/key}
  {/if}
{/snippet}

<!-- The canvas is one focus stop. Tab moves between its objects, like cells in a grid. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  bind:this={scroller}
  bind:clientWidth={width}
  bind:clientHeight={height}
  class={['scroller', { drawing: editor.tool }]}
  role="application"
  aria-label="Slide"
  tabindex="0"
  onpointerdown={press}
  {onkeydown}
  {oncopy}
  oncut={oncopy}
  {onpaste}
  oncontextmenu={(e) => {
    if (!(e.target as Element).closest('.ProseMirror')) feedback.openMenu(e, menu());
  }}
  onwheel={(e) => {
    if (!e.ctrlKey) return;
    e.preventDefault();
    if (sheet) void zoomAround(e, scroller, sheet, () => (editor.zoom = nextZoom(e, currentZoom(), 0.1)));
  }}
>
  {#if slide}
    <div
      bind:this={sheet}
      class="sheet"
      style:width="{editor.deck.width * k}px"
      style:height="{editor.deck.height * k}px"
    >
      <div class="scale" style:transform="scale({k})">
        <SlideView
          deck={editor.view}
          {slide}
          number={editor.index + 1}
          doc={editor.doc}
          editing={editor.text?.id ?? null}
          editor={typing}
          pickable
        />
      </div>
      {#each prompts as { o, text } (o.id)}
        <div
          class="prompt"
          style="left:{o.x * k}px;top:{o.y * k}px;width:{o.w * k}px;height:{o.h * k}px"
          style:font-size="{Math.max(11, Math.min(20, 17 * k))}px"
        >
          {text}
        </div>
      {/each}
      {#if guides.x !== null}<div class="guide upright" style:left="{guides.x * k}px"></div>{/if}
      {#if guides.y !== null}<div class="guide level" style:top="{guides.y * k}px"></div>{/if}
      {#each editor.objects as o (o.id)}
        <div
          class={['selection', { typing: editor.text?.id === o.id, line: isLine(o) }]}
          style="left:{o.x * k}px;top:{o.y * k}px;width:{o.w * k}px;height:{o.h * k}px"
          style:transform={o.rotation ? `rotate(${o.rotation}deg)` : null}
        >
          {#if single && isLine(o)}
            {const p = $derived(ends(o))}
            {#each [0, 1] as const as which (which)}
              <span
                class="handle"
                data-handle="end {which + 1}"
                style:left="{(p[which * 2] - o.x) * k}px"
                style:top="{(p[which * 2 + 1] - o.y) * k}px"
                style:cursor="crosshair"
                onpointerdown={(e) => moveEnd(e, which)}
                role="presentation"
              ></span>
            {/each}
          {:else if single}
            <span class="stem"></span>
            <span class="handle turn" data-handle="rotate" onpointerdown={rotate} role="presentation"></span>
            {#if !o.fixedSize}
              {#each SIDES as [x, y, name] (name)}
                {#if (x && y) || (x ? o.h : o.w) * k > 26}
                  <span
                    class="handle"
                    data-handle={name}
                    style:left="{(x + 1) * 50}%"
                    style:top="{(y + 1) * 50}%"
                    style:cursor={cursor([x, y], o.rotation)}
                    onpointerdown={(e) => handle(e, [x, y])}
                    role="presentation"
                  ></span>
                {/if}
              {/each}
            {/if}
          {/if}
        </div>
      {/each}
      {#if band}
        <div
          class="band"
          style="left:{band.x * k}px;top:{band.y * k}px;width:{band.w * k}px;height:{band.h * k}px"
        ></div>
      {/if}
    </div>
  {:else}
    <button type="button" class="none" onclick={() => editor.addSlide(0)}>Add the first slide</button>
  {/if}
</div>

<style>
  .scroller {
    position: absolute;
    inset: 0;
    display: grid;
    overflow: auto;
    background: var(--bg);
    outline: none;
  }
  .scroller:focus-visible {
    box-shadow: inset 0 0 0 2px var(--focus);
  }
  .drawing,
  .drawing :global(*) {
    cursor: crosshair !important;
  }
  .sheet {
    position: relative;
    margin: auto;
    box-shadow: var(--shadow-page);
  }
  .scale {
    width: max-content;
    transform-origin: 0 0;
  }
  .scale :global([data-object]) {
    cursor: move;
  }
  .scale :global(:is(a[href], [data-link])) {
    cursor: pointer;
  }
  .scale :global(.slide) {
    overflow: visible;
    clip-path: none;
  }
  .prompt {
    position: absolute;
    display: grid;
    place-items: center;
    outline: 1px dashed rgb(120 130 150 / 75%);
    color: #697386;
    font-family: var(--font-ui);
    text-shadow: 0 0 2px rgb(255 255 255 / 60%);
    pointer-events: none;
  }
  .guide {
    position: absolute;
    z-index: 3;
    background: #e0379b;
    pointer-events: none;
  }
  .upright {
    top: -20px;
    bottom: -20px;
    width: 1px;
  }
  .level {
    right: -20px;
    left: -20px;
    height: 1px;
  }
  .selection {
    position: absolute;
    z-index: 2;
    outline: 1.5px solid #2b57d9;
    pointer-events: none;
  }
  .selection.line {
    outline: none;
  }
  .typing {
    outline-style: dashed;
  }
  .handle {
    position: absolute;
    width: 11px;
    height: 11px;
    margin: -5.5px 0 0 -5.5px;
    border: 1.5px solid #2b57d9;
    border-radius: 50%;
    background: #fff;
    pointer-events: auto;
    touch-action: none;
  }
  .handle::after {
    position: absolute;
    inset: -5px;
    content: '';
  }
  .turn {
    top: -26px;
    left: 50%;
    cursor: grab;
  }
  .stem {
    position: absolute;
    top: -20px;
    left: 50%;
    height: 20px;
    border-left: 1.5px solid #2b57d9;
  }
  .band {
    position: absolute;
    z-index: 3;
    border: 1px solid #2b57d9;
    background: rgb(43 87 217 / 12%);
    pointer-events: none;
  }
  .none {
    margin: auto;
    padding: 18px 28px;
    border: 1px dashed var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
  }
</style>
