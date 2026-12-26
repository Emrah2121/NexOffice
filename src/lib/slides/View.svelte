<script lang="ts">
  import AArrowDown from '@lucide/svelte/icons/a-arrow-down';
  import AArrowUp from '@lucide/svelte/icons/a-arrow-up';
  import AlignCenter from '@lucide/svelte/icons/align-center';
  import AlignJustify from '@lucide/svelte/icons/align-justify';
  import AlignLeft from '@lucide/svelte/icons/align-left';
  import AlignRight from '@lucide/svelte/icons/align-right';
  import AlignPosition from '@lucide/svelte/icons/align-horizontal-justify-center';
  import AlignVertical from '@lucide/svelte/icons/align-vertical-justify-center';
  import Baseline from '@lucide/svelte/icons/baseline';
  import Bold from '@lucide/svelte/icons/bold';
  import BringToFront from '@lucide/svelte/icons/bring-to-front';
  import Clipboard from '@lucide/svelte/icons/clipboard-paste';
  import Copy from '@lucide/svelte/icons/copy';
  import CopyPlus from '@lucide/svelte/icons/copy-plus';
  import EyeOff from '@lucide/svelte/icons/eye-off';
  import FlipHorizontal from '@lucide/svelte/icons/flip-horizontal-2';
  import Image from '@lucide/svelte/icons/image';
  import IndentDecrease from '@lucide/svelte/icons/indent-decrease';
  import IndentIncrease from '@lucide/svelte/icons/indent-increase';
  import Italic from '@lucide/svelte/icons/italic';
  import LayoutTemplate from '@lucide/svelte/icons/layout-template';
  import Link from '@lucide/svelte/icons/link';
  import List from '@lucide/svelte/icons/list';
  import ListOrdered from '@lucide/svelte/icons/list-ordered';
  import Maximize from '@lucide/svelte/icons/maximize';
  import PaintBucket from '@lucide/svelte/icons/paint-bucket';
  import Palette from '@lucide/svelte/icons/palette';
  import PanelRight from '@lucide/svelte/icons/panel-right';
  import PenLine from '@lucide/svelte/icons/pen-line';
  import Play from '@lucide/svelte/icons/play';
  import Plus from '@lucide/svelte/icons/square-plus';
  import RemoveFormatting from '@lucide/svelte/icons/remove-formatting';
  import Scissors from '@lucide/svelte/icons/scissors';
  import SendToBack from '@lucide/svelte/icons/send-to-back';
  import Shapes from '@lucide/svelte/icons/shapes';
  import Strikethrough from '@lucide/svelte/icons/strikethrough';
  import Subscript from '@lucide/svelte/icons/subscript';
  import Superscript from '@lucide/svelte/icons/superscript';
  import Trash from '@lucide/svelte/icons/trash-2';
  import TvMinimalPlay from '@lucide/svelte/icons/tv-minimal-play';
  import Type from '@lucide/svelte/icons/type';
  import Underline from '@lucide/svelte/icons/underline';
  import UnfoldVertical from '@lucide/svelte/icons/unfold-vertical';
  import { onMount } from 'svelte';
  import type { Tab } from '$lib/app.svelte';
  import type { MenuEntry } from '$lib/feedback.svelte';
  import EditorFrame, { type RibbonTab } from '$lib/shell/EditorFrame.svelte';
  import ColorPanel from '$lib/ui/ColorPanel.svelte';
  import Combo from '$lib/ui/Combo.svelte';
  import Field from '$lib/ui/Field.svelte';
  import { FONTS, SIZES } from '$lib/ui/fonts';
  import RibbonButton from '$lib/ui/RibbonButton.svelte';
  import RibbonGroup from '$lib/ui/RibbonGroup.svelte';
  import ZoomControl from '$lib/ui/ZoomControl.svelte';
  import Canvas from './Canvas.svelte';
  import { css, themeSwatches } from './color';
  import type { SlidesEditor } from './editor.svelte';
  import LayoutGrid from './LayoutGrid.svelte';
  import LinkDialog from './LinkDialog.svelte';
  import ShapeGrid from './ShapeGrid.svelte';
  import Show from './Show.svelte';
  import ThemeGrid from './ThemeGrid.svelte';
  import Thumbs from './Thumbs.svelte';
  import type { Fill } from './types';

  let { tab }: { tab: Tab } = $props();
  // The view is rebuilt for each tab, so the editor never changes under it.
  // svelte-ignore state_referenced_locally
  const editor = tab.editor as SlidesEditor;
  let canvas = $state<Canvas>();
  let openTab = $state('home');
  let panelOpen = $state(false);

  const format = $derived(editor.format);
  const object = $derived(editor.object);
  const some = $derived(editor.selected.length > 0);
  const hasShape = $derived(editor.objects.some((o) => o.kind === 'shape'));
  const swatches = $derived(themeSwatches(editor.theme));
  const tabs = $derived<RibbonTab[]>([
    { id: 'home', label: 'Home' },
    { id: 'insert', label: 'Insert' },
    { id: 'design', label: 'Design' },
    { id: 'show', label: 'Slide show' },
    { id: 'view', label: 'View' },
    ...(some ? [{ id: 'shape', label: hasShape ? 'Shape' : 'Object', contextual: true }] : []),
  ]);
  const fontOptions = $derived(
    [...new Set([format.font, editor.theme.major, editor.theme.minor, ...FONTS])].map((f) => ({
      value: f,
      label: f,
      style: `font-family:"${f}"`,
    })),
  );
  const fillColor = $derived.by(() => {
    const fill = editor.objects.find((o) => o.kind === 'shape')?.fill;
    return fill?.kind === 'solid' ? fill.color : null;
  });
  const backColor = $derived(
    editor.slide?.background?.kind === 'solid' ? editor.slide.background.color : null,
  );
  const gradient = (from: string, to: string, angle: number): Fill => ({
    kind: 'gradient',
    stops: [
      [0, from],
      [1, to],
    ],
    angle,
  });
  const GRADIENTS: [name: string, fill: Fill][] = [
    ['Accent 1', gradient('accent1', 'accent1;lumMod=60000', 45)],
    ['Accent 1 to 2', gradient('accent1', 'accent2', 0)],
    ['Accent 3 to 1', gradient('accent3', 'accent1', 45)],
    ['Accent 6 to 5', gradient('accent6', 'accent5', 45)],
    ['Dark', gradient('dk2', 'dk2;lumMod=60000', 90)],
    ['Light', gradient('lt1', 'lt2;lumMod=90000', 90)],
  ];
  const DASHES: [string, string][] = [
    ['solid', 'Solid'],
    ['sysDot', 'Dots'],
    ['dash', 'Dashes'],
    ['lgDash', 'Long dashes'],
    ['dashDot', 'Dashes and dots'],
  ];

  onMount(() => {
    canvas?.focus();
    return () => editor.endText();
  });
  // Text that was being edited hands the keyboard back to the slide.
  let typing = false;
  $effect(() => {
    const now = Boolean(editor.text) || editor.showing !== null;
    const active = document.activeElement;
    if (typing && !now && (!active || active === document.body)) canvas?.focus();
    typing = now;
  });

  const command = (name: string) => () => {
    if (!editor.text) canvas?.focus();
    document.execCommand(name);
  };
  const spacing = (): MenuEntry[] =>
    [0.9, 1, 1.15, 1.5, 2].map((lines) => ({
      label: String(lines),
      checked: format.line === lines,
      run: () => editor.setParagraphs(() => ({ line: { lines } })),
    }));
  const anchors = (): MenuEntry[] =>
    (['top', 'middle', 'bottom'] as const).map((anchor) => ({
      label: { top: 'Top', middle: 'Middle', bottom: 'Bottom' }[anchor],
      checked: format.anchor === anchor,
      run: () => editor.setBody({ anchor }),
    }));
  const aligns = (): MenuEntry[] => [
    { label: 'Left edges', run: () => editor.align('left') },
    { label: 'Centres', run: () => editor.align('center') },
    { label: 'Right edges', run: () => editor.align('right') },
    'separator',
    { label: 'Tops', run: () => editor.align('top') },
    { label: 'Middles', run: () => editor.align('middle') },
    { label: 'Bottoms', run: () => editor.align('bottom') },
    'separator',
    {
      label: 'Space out across',
      disabled: editor.selected.length < 3,
      run: () => editor.distribute('x'),
    },
    { label: 'Space out down', disabled: editor.selected.length < 3, run: () => editor.distribute('y') },
  ];
  const turns = (): MenuEntry[] => [
    { label: 'Turn right 90°', run: () => turn(90) },
    { label: 'Turn left 90°', run: () => turn(270) },
    { label: 'Mirror across', run: () => editor.update((o) => ({ ...o, flipH: !o.flipH })) },
    { label: 'Mirror down', run: () => editor.update((o) => ({ ...o, flipV: !o.flipV })) },
  ];
  const turn = (by: number) => editor.update((o) => ({ ...o, rotation: (o.rotation + by) % 360 }));
  const set = (key: 'x' | 'y' | 'w' | 'h' | 'rotation', text: string) => {
    const value = Number(text);
    if (!Number.isFinite(value) || text === '') return;
    const low = key === 'w' || key === 'h' ? 1 : key === 'rotation' ? -360 : -5000;
    const next = Math.min(5000, Math.max(low, value));
    editor.update((o) => ({ ...o, [key]: key === 'rotation' ? (next + 360) % 360 : next }));
  };
</script>

{#snippet gradients(pick: (fill: Fill) => void)}
  <div class="gradients" role="group" aria-label="Gradients">
    {#each GRADIENTS as [name, fill] (name)}
      {#if fill.kind === 'gradient'}
        <button
          type="button"
          aria-label="Gradient: {name}"
          data-tip={name}
          style:background="linear-gradient({fill.angle + 90}deg,{fill.stops
            .map(([, c]) => css(c, editor.theme))
            .join(',')})"
          onclick={() => pick(fill)}
        ></button>
      {/if}
    {/each}
  </div>
{/snippet}

<EditorFrame
  {tab}
  {tabs}
  bind:current={openTab}
  history={{ undo: editor.undo, redo: editor.redo, canUndo: editor.canUndo, canRedo: editor.canRedo }}
>
  {#snippet ribbon(current: string)}
    {#if current === 'home'}
      <RibbonGroup label="Clipboard" rows>
        <div class="row">
          <RibbonButton
            icon={Clipboard}
            label="Paste"
            shortcut="Ctrl+V"
            onclick={() => void editor.pasteFromSystem()}
          />
          <RibbonButton
            icon={Copy}
            label="Copy"
            shortcut="Ctrl+C"
            disabled={!some}
            onclick={command('copy')}
          />
        </div>
        <div class="row">
          <RibbonButton
            icon={Scissors}
            label="Cut"
            shortcut="Ctrl+X"
            disabled={!some}
            onclick={command('cut')}
          />
          <RibbonButton
            icon={CopyPlus}
            label="Duplicate"
            shortcut="Ctrl+D"
            onclick={() => (some ? editor.duplicate() : editor.duplicateSlide())}
          />
        </div>
      </RibbonGroup>
      <RibbonGroup label="Slides">
        <RibbonButton
          large
          icon={Plus}
          label="New slide"
          shortcut="Ctrl+M"
          onclick={() => editor.addSlide()}
        />
        <RibbonButton large icon={LayoutTemplate} label="Layout">
          {#snippet panel(close: () => void)}
            <LayoutGrid
              {editor}
              onpick={(i) => {
                close();
                if (editor.slide) editor.setLayout(i);
                else editor.addSlide(i);
              }}
            />
          {/snippet}
        </RibbonButton>
      </RibbonGroup>
      <RibbonGroup label="Font" rows>
        <div class="row">
          <Combo
            label="Font"
            value={format.font}
            options={fontOptions}
            width={152}
            editable
            disabled={!format.text}
            onchange={(font) => editor.setRuns({ font })}
          />
          <Combo
            label="Font size"
            value={String(format.size)}
            options={SIZES.map((s) => ({ value: String(s), label: String(s) }))}
            width={60}
            editable
            disabled={!format.text}
            onchange={(v) => editor.setSize(parseFloat(v))}
          />
          <RibbonButton
            icon={AArrowUp}
            label="Larger text"
            disabled={!format.text}
            onclick={() => editor.stepSize(1)}
          />
          <RibbonButton
            icon={AArrowDown}
            label="Smaller text"
            disabled={!format.text}
            onclick={() => editor.stepSize(-1)}
          />
        </div>
        <div class="row">
          {#each [['bold', Bold, 'Bold', 'Ctrl+B'], ['italic', Italic, 'Italic', 'Ctrl+I'], ['underline', Underline, 'Underline', 'Ctrl+U'], ['strike', Strikethrough, 'Strikethrough', undefined]] as const as [key, icon, label, shortcut] (key)}
            <RibbonButton
              {icon}
              {label}
              {shortcut}
              active={format[key]}
              disabled={!format.text}
              onclick={() => editor.flip(key)}
            />
          {/each}
          <RibbonButton
            icon={Superscript}
            label="Superscript"
            active={format.shift > 0}
            disabled={!format.text}
            onclick={() => editor.setShift(0.3)}
          />
          <RibbonButton
            icon={Subscript}
            label="Subscript"
            active={format.shift < 0}
            disabled={!format.text}
            onclick={() => editor.setShift(-0.25)}
          />
          <RibbonButton icon={Baseline} label="Text colour" disabled={!format.text}>
            {#snippet panel(close: () => void)}
              <ColorPanel
                value={format.color}
                noneLabel="Automatic"
                theme={swatches}
                onpick={(color) => (close(), editor.setRuns({ color }))}
              />
            {/snippet}
          </RibbonButton>
          <RibbonButton
            icon={RemoveFormatting}
            label="Clear formatting"
            disabled={!format.text}
            onclick={() => editor.clearFormatting()}
          />
        </div>
      </RibbonGroup>
      <RibbonGroup label="Paragraph" rows>
        <div class="row">
          <RibbonButton
            icon={List}
            label="Bullets"
            active={format.list === 'bullet'}
            disabled={!format.text}
            onclick={() => editor.toggleList('bullet')}
          />
          <RibbonButton
            icon={ListOrdered}
            label="Numbering"
            active={format.list === 'number'}
            disabled={!format.text}
            onclick={() => editor.toggleList('number')}
          />
          <RibbonButton
            icon={IndentDecrease}
            label="Decrease level"
            disabled={!format.text || !format.level}
            onclick={() => editor.changeLevel(-1)}
          />
          <RibbonButton
            icon={IndentIncrease}
            label="Increase level"
            disabled={!format.text || format.level > 7}
            onclick={() => editor.changeLevel(1)}
          />
          <RibbonButton icon={UnfoldVertical} label="Line spacing" disabled={!format.text} menu={spacing} />
        </div>
        <div class="row">
          {#each [['left', AlignLeft, 'Align left', 'Ctrl+L'], ['center', AlignCenter, 'Centre', 'Ctrl+E'], ['right', AlignRight, 'Align right', 'Ctrl+R'], ['justify', AlignJustify, 'Justify', 'Ctrl+J']] as const as [align, icon, label, shortcut] (align)}
            <RibbonButton
              {icon}
              {label}
              {shortcut}
              active={format.text && format.align === align}
              disabled={!format.text}
              onclick={() => editor.setAlign(align)}
            />
          {/each}
          <RibbonButton
            icon={AlignVertical}
            label="Text position in the box"
            disabled={!format.text}
            menu={anchors}
          />
        </div>
      </RibbonGroup>
      <RibbonGroup label="Slide show">
        <RibbonButton large icon={Play} label="Present" shortcut="F5" onclick={() => editor.show(true)} />
      </RibbonGroup>
    {:else if current === 'insert'}
      <RibbonGroup label="Insert">
        <RibbonButton
          large
          icon={Plus}
          label="New slide"
          shortcut="Ctrl+M"
          onclick={() => editor.addSlide()}
        />
        <RibbonButton
          large
          icon={Type}
          label="Text box"
          active={editor.tool === 'text'}
          onclick={() => {
            editor.tool = editor.tool === 'text' ? null : 'text';
            canvas?.focus();
          }}
        />
        <RibbonButton large icon={Shapes} label="Shape">
          {#snippet panel(close: () => void)}
            <ShapeGrid
              onpick={(shape) => {
                close();
                editor.tool = shape;
                canvas?.focus();
              }}
            />
          {/snippet}
        </RibbonButton>
        <RibbonButton large icon={Image} label="Image" onclick={() => void editor.insertImage()} />
        <RibbonButton
          large
          icon={Link}
          label="Link"
          disabled={!editor.canType(object)}
          onclick={() => {
            if (!object) return;
            if (!editor.text) editor.startText(object.id, true);
            editor.linkOpen = true;
          }}
        />
      </RibbonGroup>
      {#if editor.tool}
        <p class="hint" role="status">
          Drag on the slide to draw. Press Enter to put it in the middle, or Escape to stop.
        </p>
      {/if}
    {:else if current === 'design'}
      <RibbonGroup label="Theme">
        <RibbonButton large icon={Palette} label="Themes">
          {#snippet panel(close: () => void)}<ThemeGrid {editor} onpick={close} />{/snippet}
        </RibbonButton>
      </RibbonGroup>
      <RibbonGroup label="Background">
        <RibbonButton large icon={PaintBucket} label="Background" disabled={!editor.slide}>
          {#snippet panel(close: () => void)}
            <ColorPanel
              value={backColor}
              noneLabel="Background of the layout"
              theme={swatches}
              onpick={(color) => (
                close(),
                editor.setBackground(color ? { kind: 'solid', color } : undefined)
              )}
            >
              {@render gradients((fill) => (close(), editor.setBackground(fill)))}
            </ColorPanel>
          {/snippet}
        </RibbonButton>
        <RibbonButton
          large
          icon={Image}
          label="Picture"
          disabled={!editor.slide}
          onclick={() => void editor.setBackgroundImage()}
        />
        <RibbonButton
          large
          icon={CopyPlus}
          label="Apply to all"
          disabled={!editor.slide}
          onclick={() => editor.setBackground(editor.slide?.background, true)}
        />
      </RibbonGroup>
    {:else if current === 'show'}
      <RibbonGroup label="Start">
        <RibbonButton large icon={Play} label="From start" shortcut="F5" onclick={() => editor.show(true)} />
        <RibbonButton
          large
          icon={TvMinimalPlay}
          label="From this slide"
          shortcut="Shift+F5"
          onclick={() => editor.show(false)}
        />
      </RibbonGroup>
      <RibbonGroup label="Slide">
        <RibbonButton
          large
          icon={EyeOff}
          label="Hide slide"
          active={editor.slide?.hidden}
          disabled={!editor.slide}
          onclick={editor.toggleHidden}
        />
      </RibbonGroup>
    {:else if current === 'view'}
      <RibbonGroup label="Zoom">
        <RibbonButton
          large
          icon={Maximize}
          label="Fit"
          active={editor.zoom === null}
          onclick={() => (editor.zoom = null)}
        />
      </RibbonGroup>
      <RibbonGroup label="Panels">
        <RibbonButton
          large
          icon={PanelRight}
          label="Properties"
          active={panelOpen}
          onclick={() => (panelOpen = !panelOpen)}
        />
      </RibbonGroup>
    {:else if current === 'shape'}
      <RibbonGroup label="Look">
        <RibbonButton large icon={PaintBucket} label="Fill" disabled={!hasShape}>
          {#snippet panel(close: () => void)}
            <ColorPanel
              value={fillColor}
              noneLabel="No fill"
              theme={swatches}
              onpick={(color) => (close(), editor.setFill(color ? { kind: 'solid', color } : undefined))}
            >
              {@render gradients((fill) => (close(), editor.setFill(fill)))}
            </ColorPanel>
          {/snippet}
        </RibbonButton>
        <RibbonButton large icon={PenLine} label="Outline">
          {#snippet panel(close: () => void)}
            {const line = $derived(editor.objects[0]?.line)}
            <ColorPanel
              value={line?.color ?? null}
              noneLabel="No outline"
              theme={swatches}
              onpick={(color) => (close(), editor.setLine(color ? { color } : null))}
            >
              <div class="outline">
                <label>
                  Width
                  <select
                    value={String(line?.width ?? '')}
                    onchange={(e) => editor.setLine({ width: Number(e.currentTarget.value) })}
                  >
                    {#if line && ![0.5, 1, 1.5, 2.25, 3, 4.5, 6].includes(line.width)}
                      <option value={String(line.width)}>{line.width} pt</option>
                    {/if}
                    {#each [0.5, 1, 1.5, 2.25, 3, 4.5, 6] as w (w)}<option value={String(w)}>
                        {w} pt
                      </option>{/each}
                  </select>
                </label>
                <label>
                  Style
                  <select
                    value={line?.dash ?? ''}
                    onchange={(e) => editor.setLine({ dash: e.currentTarget.value })}
                  >
                    {#each DASHES as [value, label] (value)}<option {value}>{label}</option>{/each}
                  </select>
                </label>
              </div>
            </ColorPanel>
          {/snippet}
        </RibbonButton>
      </RibbonGroup>
      <RibbonGroup label="Arrange">
        <RibbonButton
          large
          icon={BringToFront}
          label="Forward"
          menu={() => [
            { label: 'Bring forward', shortcut: 'Ctrl+]', run: () => editor.order('forward') },
            { label: 'Bring to front', shortcut: 'Ctrl+Shift+]', run: () => editor.order('front') },
          ]}
        />
        <RibbonButton
          large
          icon={SendToBack}
          label="Backward"
          menu={() => [
            { label: 'Send backward', shortcut: 'Ctrl+[', run: () => editor.order('backward') },
            { label: 'Send to back', shortcut: 'Ctrl+Shift+[', run: () => editor.order('back') },
          ]}
        />
        <RibbonButton large icon={AlignPosition} label="Align" menu={aligns} />
        <RibbonButton large icon={FlipHorizontal} label="Turn" menu={turns} />
      </RibbonGroup>
      <RibbonGroup label="Object">
        <RibbonButton
          large
          icon={PanelRight}
          label="Properties"
          active={panelOpen}
          onclick={() => (panelOpen = !panelOpen)}
        />
        <RibbonButton large icon={Trash} label="Delete" shortcut="Del" onclick={() => editor.remove()} />
      </RibbonGroup>
    {/if}
  {/snippet}

  <div class="split">
    <Thumbs {editor} />
    <div class="stage"><Canvas bind:this={canvas} {editor} /></div>
  </div>
  {#if editor.linkOpen && editor.text}<LinkDialog {editor} />{/if}
  {#if editor.showing !== null}<Show {editor} />{/if}

  {#snippet panel()}
    {#if panelOpen}
      <aside aria-label="Object properties">
        {#if object}
          <h2>{object.name || object.label || 'Object'}</h2>
          <div class="pairs">
            {#each [['x', 'Left (pt)'], ['y', 'Top (pt)'], ['w', 'Width (pt)'], ['h', 'Height (pt)'], ['rotation', 'Angle (°)']] as const as [key, label] (key)}
              <Field {label}>
                <input
                  type="number"
                  step="1"
                  value={Math.round(object[key] * 10) / 10}
                  disabled={object.fixedSize && (key === 'w' || key === 'h')}
                  onchange={(e) => set(key, e.currentTarget.value)}
                />
              </Field>
            {/each}
          </div>
          <Field label="Description for screen readers">
            <textarea
              rows="3"
              value={object.alt ?? ''}
              onchange={(e) => {
                const alt = e.currentTarget.value;
                editor.update((o) => ({ ...o, alt }));
              }}></textarea>
          </Field>
        {:else}
          <h2>Properties</h2>
          <p>Select one object to see its place, size and description.</p>
        {/if}
      </aside>
    {/if}
  {/snippet}

  {#snippet status()}
    <span>
      {editor.slides.length ? `Slide ${editor.index + 1} of ${editor.slides.length}` : 'No slides'}
    </span>
    {#if editor.slide}<span>{editor.deck.layouts[editor.slide.layout].name}</span>{/if}
    {#if tab.saving}<span>Saving…</span>{/if}
    <span class="push"></span>
    <button type="button" class="fit" onclick={() => (editor.zoom = null)}>Fit</button>
    <ZoomControl value={canvas?.currentZoom() ?? 1} min={0.1} onchange={(z) => (editor.zoom = z)} />
  {/snippet}
</EditorFrame>

<style>
  .split {
    position: absolute;
    inset: 0;
    display: flex;
  }
  .stage {
    position: relative;
    flex: 1;
    min-width: 0;
  }
  .hint {
    padding: 0 12px;
    color: var(--text-2);
  }
  aside {
    flex: none;
    width: 240px;
    padding: 14px;
    overflow: auto;
    border-left: 1px solid var(--border);
    background: var(--surface);
  }
  aside h2 {
    margin-bottom: 12px;
    font-size: var(--text-md);
    font-weight: 600;
  }
  aside p {
    color: var(--text-2);
  }
  .pairs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    column-gap: 10px;
  }
  .fit {
    height: 20px;
    padding: 0 8px;
    border: 0;
    border-radius: 3px;
    background: none;
  }
  .fit:hover {
    background: var(--hover);
  }
  .gradients {
    display: flex;
    gap: 6px;
    margin-top: 10px;
  }
  .gradients button {
    flex: 1;
    height: 24px;
    border: 1px solid rgb(128 128 128 / 35%);
    border-radius: 4px;
  }
  .gradients button:hover {
    outline: 2px solid var(--focus);
  }
  .outline {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-top: 10px;
  }
  .outline label {
    color: var(--text-2);
    font-size: var(--text-sm);
  }
  .outline select {
    width: 100%;
    height: 28px;
    margin-top: 3px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
  }
</style>
