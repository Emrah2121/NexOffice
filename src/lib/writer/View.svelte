<script lang="ts">
  import AlignCenter from '@lucide/svelte/icons/align-center';
  import AlignJustify from '@lucide/svelte/icons/align-justify';
  import AlignLeft from '@lucide/svelte/icons/align-left';
  import AlignRight from '@lucide/svelte/icons/align-right';
  import AArrowDown from '@lucide/svelte/icons/a-arrow-down';
  import AArrowUp from '@lucide/svelte/icons/a-arrow-up';
  import Bold from '@lucide/svelte/icons/bold';
  import BookOpen from '@lucide/svelte/icons/book-open';
  import Columns from '@lucide/svelte/icons/between-vertical-start';
  import FileInput from '@lucide/svelte/icons/file-input';
  import FilePen from '@lucide/svelte/icons/file-pen';
  import Hash from '@lucide/svelte/icons/hash';
  import Highlighter from '@lucide/svelte/icons/highlighter';
  import Image from '@lucide/svelte/icons/image';
  import IndentDecrease from '@lucide/svelte/icons/indent-decrease';
  import IndentIncrease from '@lucide/svelte/icons/indent-increase';
  import Italic from '@lucide/svelte/icons/italic';
  import Link from '@lucide/svelte/icons/link';
  import List from '@lucide/svelte/icons/list';
  import ListOrdered from '@lucide/svelte/icons/list-ordered';
  import ListRestart from '@lucide/svelte/icons/list-restart';
  import MoveHorizontal from '@lucide/svelte/icons/move-horizontal';
  import PaintBucket from '@lucide/svelte/icons/paint-bucket';
  import PanelRight from '@lucide/svelte/icons/panel-right';
  import RemoveFormatting from '@lucide/svelte/icons/remove-formatting';
  import Replace from '@lucide/svelte/icons/replace';
  import Rows from '@lucide/svelte/icons/between-horizontal-start';
  import Search from '@lucide/svelte/icons/search';
  import SeparatorHorizontal from '@lucide/svelte/icons/separator-horizontal';
  import SpellCheck from '@lucide/svelte/icons/spell-check';
  import Strikethrough from '@lucide/svelte/icons/strikethrough';
  import Subscript from '@lucide/svelte/icons/subscript';
  import Superscript from '@lucide/svelte/icons/superscript';
  import Table from '@lucide/svelte/icons/table';
  import TableCellsMerge from '@lucide/svelte/icons/table-cells-merge';
  import TableCellsSplit from '@lucide/svelte/icons/table-cells-split';
  import TableOfContents from '@lucide/svelte/icons/table-of-contents';
  import TextSize from '@lucide/svelte/icons/case-upper';
  import Trash from '@lucide/svelte/icons/trash-2';
  import Baseline from '@lucide/svelte/icons/baseline';
  import Underline from '@lucide/svelte/icons/underline';
  import UnfoldVertical from '@lucide/svelte/icons/unfold-vertical';
  import WrapText from '@lucide/svelte/icons/file-text';
  import {
    addColumnAfter,
    addColumnBefore,
    addRowAfter,
    addRowBefore,
    deleteColumn,
    deleteRow,
    deleteTable,
    mergeCells,
    setCellAttr,
    splitCell,
  } from 'prosemirror-tables';
  import { onDestroy, onMount } from 'svelte';
  import type { Tab } from '$lib/app.svelte';
  import type { MenuEntry } from '$lib/feedback.svelte';
  import { settings } from '$lib/settings.svelte';
  import EditorFrame, { type RibbonTab } from '$lib/shell/EditorFrame.svelte';
  import ColorPanel from '$lib/ui/ColorPanel.svelte';
  import Combo from '$lib/ui/Combo.svelte';
  import Field from '$lib/ui/Field.svelte';
  import { FONTS, SIZES } from '$lib/ui/fonts';
  import RibbonButton from '$lib/ui/RibbonButton.svelte';
  import RibbonGroup from '$lib/ui/RibbonGroup.svelte';
  import ZoomControl from '$lib/ui/ZoomControl.svelte';
  import { isNotch, nextZoom, zoomAround } from '$lib/ui/zoom';
  import * as cmd from './commands';
  import Dialogs from './Dialogs.svelte';
  import type { WriterEditor } from './editor.svelte';
  import FindBar from './FindBar.svelte';
  import { MARGINS, PAGE_SIZES } from './pages';
  import { schema } from './schema';
  import { styleSheet } from './styles';
  import '../../styles/document.css';

  let { tab }: { tab: Tab } = $props();
  // The view is rebuilt for each tab, so the editor never changes under it.
  // svelte-ignore state_referenced_locally
  const editor = tab.editor as WriterEditor;
  let scroller: HTMLDivElement;
  let paper: HTMLDivElement;
  let place: HTMLDivElement;
  let openTab = $state('home');
  let panelOpen = $state(false);
  let picker = $state({ rows: 0, columns: 0 });

  const info = $derived(editor.info);
  const page = $derived(editor.page);
  const tabs = $derived<RibbonTab[]>([
    { id: 'home', label: 'Home' },
    { id: 'insert', label: 'Insert' },
    { id: 'layout', label: 'Layout' },
    { id: 'references', label: 'References' },
    { id: 'review', label: 'Review' },
    { id: 'view', label: 'View' },
    ...(info.inTable ? [{ id: 'table', label: 'Table', contextual: true }] : []),
    ...(info.image ? [{ id: 'picture', label: 'Picture', contextual: true }] : []),
  ]);
  const scope = `writer-${editor.tab.id}`;
  const sheet = styleSheet(editor.styles, editor.defaultStyle, `.${scope} .nex-doc`);
  const STYLE_ORDER = [
    'Normal',
    'Title',
    'Subtitle',
    'heading 1',
    'heading 2',
    'heading 3',
    'heading 4',
    'Quote',
    'List Paragraph',
  ];
  const styleOptions = editor.styles
    .filter((s) => !/^(toc|header|footer|footnote|endnote|balloon|annotation|index)/i.test(s.name))
    .sort((a, b) => rank(a.name) - rank(b.name))
    .map((s) => ({
      value: s.id,
      label: s.name.replace(/^h(?=eading \d)/, 'H'),
      style: `font-weight:${s.bold ? 600 : 400};font-size:${Math.min(20, Math.max(12, s.size ?? 11))}px`,
    }));
  function rank(name: string) {
    const at = STYLE_ORDER.findIndex((n) => n.toLowerCase() === name.toLowerCase());
    return at < 0 ? 99 : at;
  }
  const fontOptions = $derived(
    [...new Set([info.font, ...FONTS])].map((f) => ({ value: f, label: f, style: `font-family:"${f}"` })),
  );

  onMount(() => {
    const style = document.createElement('style');
    style.textContent = sheet;
    document.head.append(style);
    editor.mount(place);
    scroller.scrollTop = editor.scrollTop;
    editor.view?.focus();
    return () => {
      editor.scrollTop = scroller.scrollTop;
      editor.unmount();
      style.remove();
    };
  });

  $effect(() => {
    void settings.values.spellcheck;
    editor.view?.setProps({});
  });

  const lineMenu = (): MenuEntry[] => [
    ...[1, 1.08, 1.15, 1.5, 2, 2.5, 3].map((line) => ({
      label: String(line),
      checked: info.line === line,
      run: () => editor.setSpacing({ line }),
    })),
    'separator',
    { label: 'Add space before paragraph', run: () => editor.setSpacing({ before: (info.before ?? 0) + 6 }) },
    {
      label: 'Remove space before paragraph',
      disabled: !info.before,
      run: () => editor.setSpacing({ before: 0 }),
    },
    { label: 'Add space after paragraph', run: () => editor.setSpacing({ after: (info.after ?? 0) + 6 }) },
    {
      label: 'Remove space after paragraph',
      disabled: !info.after,
      run: () => editor.setSpacing({ after: 0 }),
    },
  ];
  const near = (a: number, b: number) => Math.abs(a - b) < 0.6;
  const marginMenu = (): MenuEntry[] => [
    ...MARGINS.map(({ name, all: [top, right, bottom, left] }) => ({
      label: `${name} (${left} mm sides)`,
      checked: near(page.top, top) && near(page.left, left) && near(page.right, right),
      run: () => editor.setPage({ ...page, top, right, bottom, left }),
    })),
    'separator',
    { label: 'Custom…', run: () => (editor.pageOpen = true) },
  ];
  const sizeMenu = (): MenuEntry[] => [
    ...PAGE_SIZES.map((size) => {
      const wide = page.width > page.height;
      const width = wide ? size.height : size.width;
      const height = wide ? size.width : size.height;
      return {
        label: `${size.name} (${size.width} × ${size.height} mm)`,
        checked: near(page.width, width) && near(page.height, height),
        run: () => editor.setPage({ ...page, width, height }),
      };
    }),
    'separator',
    { label: 'Custom…', run: () => (editor.pageOpen = true) },
  ];
  const turn = (wide: boolean) => {
    if (wide !== page.width > page.height)
      editor.setPage({ ...page, width: page.height, height: page.width });
  };
  const numberMenu = (): MenuEntry[] =>
    (['header', 'footer'] as const).flatMap((which) =>
      (['left', 'center', 'right'] as const).map((align) => ({
        label: `${which === 'header' ? 'Top' : 'Bottom'}, ${align === 'center' ? 'centre' : align}`,
        run: () =>
          editor.setHeaderFooter(which, [{ text: '{page}', align: align === 'left' ? null : align }]),
      })),
    );
  /** While two fingers move, the page is only scaled: laying out a long text takes too long. */
  let pinch = $state<{ factor: number; origin: string } | null>(null);
  let settle: ReturnType<typeof setTimeout> | undefined;
  onDestroy(() => clearTimeout(settle));

  function onwheel(event: WheelEvent) {
    if (!event.ctrlKey) return;
    event.preventDefault();
    const zoom = editor.zoom * (pinch?.factor ?? 1);
    const next = nextZoom(event, zoom);
    clearTimeout(settle);
    const apply = () =>
      zoomAround(event, scroller, paper, () => {
        pinch = null;
        editor.zoom = next;
      });
    if (isNotch(event)) {
      void apply();
      return;
    }
    const box = paper.getBoundingClientRect();
    const origin = pinch?.origin ?? `${event.clientX - box.left}px ${event.clientY - box.top}px`;
    pinch = { factor: next / editor.zoom, origin };
    settle = setTimeout(apply, 120);
  }

  const mm = (value: number) => `${value * editor.zoom}mm`;
  const preview = (text: string) => text.replaceAll('{page}', '1').replaceAll('{pages}', '…');
</script>

<EditorFrame
  {tab}
  {tabs}
  bind:current={openTab}
  history={{ undo: editor.undo, redo: editor.redo, canUndo: info.canUndo, canRedo: info.canRedo }}
>
  {#snippet ribbon(current: string)}
    {#if current === 'home'}
      <RibbonGroup label="Style">
        <Combo
          label="Paragraph style"
          value={info.style}
          options={styleOptions}
          width={128}
          onchange={(v) => editor.setStyle(v)}
        />
      </RibbonGroup>
      <RibbonGroup label="Font" rows>
        <div class="row">
          <Combo
            label="Font"
            value={info.font}
            options={fontOptions}
            width={152}
            editable
            onchange={editor.setFont}
          />
          <Combo
            label="Font size"
            value={String(info.size)}
            options={SIZES.map((s) => ({ value: String(s), label: String(s) }))}
            width={60}
            editable
            onchange={(v) => editor.setSize(parseFloat(v))}
          />
          <RibbonButton icon={AArrowUp} label="Larger text" onclick={() => editor.stepSize(1)} />
          <RibbonButton icon={AArrowDown} label="Smaller text" onclick={() => editor.stepSize(-1)} />
        </div>
        <div class="row">
          <RibbonButton
            icon={Bold}
            label="Bold"
            shortcut="Ctrl+B"
            active={info.bold}
            onclick={() => editor.toggle('bold')}
          />
          <RibbonButton
            icon={Italic}
            label="Italic"
            shortcut="Ctrl+I"
            active={info.italic}
            onclick={() => editor.toggle('italic')}
          />
          <RibbonButton
            icon={Underline}
            label="Underline"
            shortcut="Ctrl+U"
            active={info.underline}
            onclick={() => editor.toggle('underline')}
          />
          <RibbonButton
            icon={Strikethrough}
            label="Strikethrough"
            active={info.strike}
            onclick={() => editor.toggle('strike')}
          />
          <RibbonButton
            icon={Superscript}
            label="Superscript"
            active={info.vert === 'superscript'}
            onclick={() => editor.toggleVert('superscript')}
          />
          <RibbonButton
            icon={Subscript}
            label="Subscript"
            active={info.vert === 'subscript'}
            onclick={() => editor.toggleVert('subscript')}
          />
          <RibbonButton icon={Baseline} label="Text colour">
            {#snippet panel(close: () => void)}
              <ColorPanel
                value={info.color}
                noneLabel="Automatic"
                onpick={(c) => (close(), editor.setColor(c))}
              />
            {/snippet}
          </RibbonButton>
          <RibbonButton icon={Highlighter} label="Highlight">
            {#snippet panel(close: () => void)}
              <ColorPanel
                value={info.highlight}
                noneLabel="No highlight"
                onpick={(c) => (close(), editor.setHighlight(c))}
              />
            {/snippet}
          </RibbonButton>
          <RibbonButton
            icon={RemoveFormatting}
            label="Clear formatting"
            onclick={() => editor.run(cmd.clearFormatting)}
          />
        </div>
      </RibbonGroup>
      <RibbonGroup label="Paragraph" rows>
        <div class="row">
          <RibbonButton
            icon={List}
            label="Bullets"
            shortcut="Ctrl+Shift+8"
            active={info.list === 'bullet'}
            onclick={() => editor.toggleList('bullet')}
          />
          <RibbonButton
            icon={ListOrdered}
            label="Numbering"
            shortcut="Ctrl+Shift+7"
            active={info.list === 'ordered'}
            onclick={() => editor.toggleList('ordered')}
          />
          <RibbonButton
            icon={ListRestart}
            label="Restart numbering"
            disabled={info.list !== 'ordered'}
            onclick={() => editor.restartList()}
          />
          <RibbonButton
            icon={IndentDecrease}
            label="Decrease indent"
            onclick={() => editor.run(cmd.changeIndent(-18))}
          />
          <RibbonButton
            icon={IndentIncrease}
            label="Increase indent"
            onclick={() => editor.run(cmd.changeIndent(18))}
          />
        </div>
        <div class="row">
          <RibbonButton
            icon={AlignLeft}
            label="Align left"
            shortcut="Ctrl+L"
            active={info.align === 'left'}
            onclick={() => editor.setAlign('left')}
          />
          <RibbonButton
            icon={AlignCenter}
            label="Centre"
            shortcut="Ctrl+E"
            active={info.align === 'center'}
            onclick={() => editor.setAlign('center')}
          />
          <RibbonButton
            icon={AlignRight}
            label="Align right"
            shortcut="Ctrl+R"
            active={info.align === 'right'}
            onclick={() => editor.setAlign('right')}
          />
          <RibbonButton
            icon={AlignJustify}
            label="Justify"
            shortcut="Ctrl+J"
            active={info.align === 'justify'}
            onclick={() => editor.setAlign('justify')}
          />
          <RibbonButton icon={UnfoldVertical} label="Line and paragraph spacing" menu={lineMenu} />
        </div>
      </RibbonGroup>
      <RibbonGroup label="Editing">
        <RibbonButton
          large
          icon={Search}
          label="Find"
          shortcut="Ctrl+F"
          onclick={() => editor.openFind(false)}
        />
        <RibbonButton
          large
          icon={Replace}
          label="Replace"
          shortcut="Ctrl+H"
          onclick={() => editor.openFind(true)}
        />
      </RibbonGroup>
    {:else if current === 'insert'}
      <RibbonGroup label="Insert">
        <RibbonButton large icon={Table} label="Table">
          {#snippet panel(close: () => void)}
            <div
              class="picker"
              role="grid"
              aria-label="Table size"
              tabindex="-1"
              onpointerleave={() => (picker = { rows: 0, columns: 0 })}
            >
              {#each { length: 8 } as _, r (r)}
                {#each { length: 10 } as _, c (c)}
                  <button
                    type="button"
                    class={{ on: r < picker.rows && c < picker.columns }}
                    aria-label="{r + 1} by {c + 1} table"
                    onpointerenter={() => (picker = { rows: r + 1, columns: c + 1 })}
                    onfocus={() => (picker = { rows: r + 1, columns: c + 1 })}
                    onclick={() => (close(), editor.run(cmd.insertTable(r + 1, c + 1)))}
                  ></button>
                {/each}
              {/each}
            </div>
            <p class="picker-label">
              {picker.rows ? `${picker.rows} rows, ${picker.columns} columns` : 'Choose a size'}
            </p>
          {/snippet}
        </RibbonButton>
        <RibbonButton large icon={Image} label="Image" onclick={() => void editor.insertImage()} />
        <RibbonButton
          large
          icon={Link}
          label="Link"
          shortcut="Ctrl+Shift+K"
          onclick={() => (editor.linkOpen = true)}
        />
        <RibbonButton
          large
          icon={SeparatorHorizontal}
          label="Page break"
          shortcut="Ctrl+Enter"
          onclick={() => editor.run(cmd.insertInline(schema.nodes.page_break.create()))}
        />
      </RibbonGroup>
      <RibbonGroup label="Header and footer">
        <RibbonButton
          large
          icon={FilePen}
          label="Header and footer"
          onclick={() => (editor.headerOpen = true)}
        />
        <RibbonButton large icon={Hash} label="Page number" menu={numberMenu} />
      </RibbonGroup>
    {:else if current === 'layout'}
      <RibbonGroup label="Page">
        <RibbonButton large icon={FileInput} label="Margins" menu={marginMenu} />
        <RibbonButton
          large
          icon={WrapText}
          label="Orientation"
          menu={() => [
            { label: 'Portrait', checked: page.width <= page.height, run: () => turn(false) },
            { label: 'Landscape', checked: page.width > page.height, run: () => turn(true) },
          ]}
        />
        <RibbonButton large icon={TextSize} label="Size" menu={sizeMenu} />
      </RibbonGroup>
      <RibbonGroup label="Paragraph">
        <RibbonButton large icon={UnfoldVertical} label="Spacing" menu={lineMenu} />
        <RibbonButton
          large
          icon={IndentDecrease}
          label="Less indent"
          onclick={() => editor.run(cmd.changeIndent(-18))}
        />
        <RibbonButton
          large
          icon={IndentIncrease}
          label="More indent"
          onclick={() => editor.run(cmd.changeIndent(18))}
        />
      </RibbonGroup>
    {:else if current === 'references'}
      <RibbonGroup label="Contents">
        <RibbonButton
          large
          icon={TableOfContents}
          label={editor.hasContents ? 'Update contents' : 'Contents'}
          onclick={() => editor.updateContents()}
        />
        <RibbonButton
          large
          icon={Link}
          label="Link"
          shortcut="Ctrl+Shift+K"
          onclick={() => (editor.linkOpen = true)}
        />
      </RibbonGroup>
    {:else if current === 'review'}
      <RibbonGroup label="Proofing">
        <RibbonButton
          large
          icon={SpellCheck}
          label="Spelling"
          active={settings.values.spellcheck}
          onclick={() => settings.set('spellcheck', !settings.values.spellcheck)}
        />
        <RibbonButton
          large
          icon={Replace}
          label="Replace"
          shortcut="Ctrl+H"
          onclick={() => editor.openFind(true)}
        />
      </RibbonGroup>
      <RibbonGroup label="Statistics">
        <dl class="numbers">
          <dt>Words</dt>
          <dd>{editor.words.words.toLocaleString()}</dd>
          <dt>Characters</dt>
          <dd>{editor.words.characters.toLocaleString()}</dd>
        </dl>
      </RibbonGroup>
    {:else if current === 'view'}
      <RibbonGroup label="Zoom">
        <RibbonButton large icon={BookOpen} label="100%" onclick={() => (editor.zoom = 1)} />
        <RibbonButton
          large
          icon={MoveHorizontal}
          label="Page width"
          onclick={() =>
            (editor.zoom = Math.min(
              3,
              Math.max(0.3, (scroller.clientWidth - 48) / ((page.width / 25.4) * 96)),
            ))}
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
    {:else if current === 'table'}
      <RibbonGroup label="Rows">
        <RibbonButton large icon={Rows} label="Row above" onclick={() => editor.run(addRowBefore)} />
        <RibbonButton large icon={Rows} label="Row below" onclick={() => editor.run(addRowAfter)} />
      </RibbonGroup>
      <RibbonGroup label="Columns">
        <RibbonButton large icon={Columns} label="Column left" onclick={() => editor.run(addColumnBefore)} />
        <RibbonButton large icon={Columns} label="Column right" onclick={() => editor.run(addColumnAfter)} />
      </RibbonGroup>
      <RibbonGroup label="Cells">
        <RibbonButton
          large
          icon={TableCellsMerge}
          label="Merge"
          disabled={!mergeCells(editor.state)}
          onclick={() => editor.run(mergeCells)}
        />
        <RibbonButton
          large
          icon={TableCellsSplit}
          label="Split"
          disabled={!splitCell(editor.state)}
          onclick={() => editor.run(splitCell)}
        />
        <RibbonButton large icon={PaintBucket} label="Shading">
          {#snippet panel(close: () => void)}
            <ColorPanel
              value={null}
              noneLabel="No shading"
              onpick={(c) => (close(), editor.run(setCellAttr('background', c)))}
            />
          {/snippet}
        </RibbonButton>
      </RibbonGroup>
      <RibbonGroup label="Delete">
        <RibbonButton
          large
          icon={Trash}
          label="Delete"
          menu={() => [
            { label: 'Delete row', run: () => editor.run(deleteRow) },
            { label: 'Delete column', run: () => editor.run(deleteColumn) },
            { label: 'Delete table', danger: true, run: () => editor.run(deleteTable) },
          ]}
        />
      </RibbonGroup>
    {:else if current === 'picture' && info.image}
      {const image = $derived(info.image)}
      <RibbonGroup label="Size">
        {#each ['width', 'height'] as const as side (side)}
          <label class="measure">
            {side === 'width' ? 'Width' : 'Height'} (pt)
            <input
              type="number"
              min="4"
              max="2000"
              value={Math.round(image[side])}
              onchange={(e) => {
                const value = Math.min(2000, Math.max(4, Number(e.currentTarget.value) || image[side]));
                const scale = value / image[side];
                editor.setImage({ width: image.width * scale, height: image.height * scale });
              }}
            />
          </label>
        {/each}
      </RibbonGroup>
      <RibbonGroup label="Accessibility">
        <label class="measure wide">
          Description for screen readers
          <input value={image.alt} onchange={(e) => editor.setImage({ alt: e.currentTarget.value })} />
        </label>
      </RibbonGroup>
    {/if}
  {/snippet}

  {#if editor.findOpen}<FindBar {editor} />{/if}
  <!-- Clicking beside the text puts the cursor in the document. -->
  <div
    bind:this={scroller}
    class="scroller"
    role="presentation"
    onmousedown={(e) => {
      if (e.target === scroller) {
        e.preventDefault();
        editor.view?.focus();
      }
    }}
    {onwheel}
  >
    <div
      bind:this={paper}
      style:transform={pinch && `scale(${pinch.factor})`}
      style:transform-origin={pinch?.origin}
      style:will-change={pinch && 'transform'}
      class={['paper', scope]}
      style:width={mm(page.width)}
      style:min-height={mm(page.height)}
    >
      {#each ['header', 'footer'] as const as which (which)}
        <button
          type="button"
          class={['margin', which]}
          style:height={mm(which === 'header' ? page.top : page.bottom)}
          style:padding="0 {mm(page.right)} 0 {mm(page.left)}"
          aria-label="Edit {which}"
          data-tip="Double-click to edit the {which}"
          ondblclick={() => (editor.headerOpen = true)}
          onkeydown={(e) => e.key === 'Enter' && (editor.headerOpen = true)}
        >
          {#each editor[which].paragraphs as p, i (i)}
            <span style:text-align={p.align ?? 'left'} style:zoom={editor.zoom}>
              {preview(p.text) || ' '}
            </span>
          {/each}
        </button>
      {/each}
      <div
        bind:this={place}
        class="text"
        style:zoom={editor.zoom}
        style:min-height="{page.height}mm"
        style:padding="{page.top}mm {page.right}mm {page.bottom}mm {page.left}mm"
      ></div>
    </div>
  </div>
  <Dialogs {editor} />

  {#snippet panel()}
    {#if panelOpen}
      <aside aria-label="Paragraph properties">
        <h2>Paragraph</h2>
        {#each [['indent', 'Left indent (pt)'], ['firstLine', 'First line indent (pt)'], ['before', 'Space before (pt)'], ['after', 'Space after (pt)'], ['line', 'Line spacing (multiple)']] as const as [key, label] (key)}
          <Field {label}>
            <input
              type="number"
              step={key === 'line' ? 0.05 : 1}
              value={info[key] ?? 0}
              onchange={(e) => {
                const value = Number(e.currentTarget.value);
                const low = key === 'firstLine' ? -400 : key === 'line' ? 0.5 : 0;
                if (Number.isFinite(value)) editor.setSpacing({ [key]: Math.min(400, Math.max(low, value)) });
              }}
            />
          </Field>
        {/each}
      </aside>
    {/if}
  {/snippet}

  {#snippet status()}
    <span>{editor.words.words.toLocaleString()} {editor.words.words === 1 ? 'word' : 'words'}</span>
    <span>{editor.words.characters.toLocaleString()} characters</span>
    {#if tab.saving}<span>Saving…</span>{/if}
    <span class="push">
      {page.width > page.height ? 'Landscape' : 'Portrait'}, {Math.round(page.width)} × {Math.round(
        page.height,
      )} mm
    </span>
    <ZoomControl value={editor.zoom * (pinch?.factor ?? 1)} onchange={(z) => (editor.zoom = z)} />
  {/snippet}
</EditorFrame>

<style>
  .scroller {
    position: absolute;
    inset: 0;
    padding: 24px;
    overflow: auto;
    background: var(--bg);
  }
  .paper {
    position: relative;
    margin: 0 auto;
    background: #fff;
    box-shadow: var(--shadow-page);
  }
  .margin {
    position: absolute;
    right: 0;
    left: 0;
    z-index: 1;
    display: flex;
    flex-direction: column;
    justify-content: center;
    border: 0;
    background: none;
    color: #59616f;
    /* Opens with a double click only. */
    cursor: default;
    font:
      9pt Calibri,
      sans-serif;
  }
  .margin span {
    width: 100%;
    white-space: pre;
    overflow: hidden;
  }
  .header {
    top: 0;
  }
  .footer {
    bottom: 0;
  }
  .text {
    display: flex;
    flex-direction: column;
  }
  .text > :global(.ProseMirror) {
    flex: 1;
    outline: none;
    user-select: text;
    cursor: text;
  }
  .text :global(.ProseMirror-selectednode:not(.image)) {
    outline: 2px solid var(--focus);
  }
  .text :global(.ProseMirror-gapcursor) {
    position: absolute;
    display: none;
    pointer-events: none;
  }
  .text :global(.ProseMirror-focused .ProseMirror-gapcursor) {
    display: block;
    width: 20px;
    border-top: 1px solid #000;
  }
  .text :global(.selectedCell::after) {
    position: absolute;
    inset: 0;
    background: rgb(43 87 217 / 18%);
    content: '';
    pointer-events: none;
  }
  .text :global(.column-resize-handle) {
    position: absolute;
    top: 0;
    right: -2px;
    bottom: 0;
    z-index: 2;
    width: 4px;
    background: #2b57d9;
    pointer-events: none;
  }
  .text :global(.resize-cursor) {
    cursor: col-resize;
  }
  .text :global(table.plain td) {
    border: 1px dotted #c5ccd8;
  }
  .text :global(.page-break) {
    display: block;
    margin: 10px 0;
    border-top: 1px dashed #8a94a6;
    color: #657085;
    font:
      11px/18px 'Segoe UI',
      sans-serif;
    text-align: center;
    text-indent: 0;
  }
  .text :global(.page-break::after) {
    content: 'Page break';
  }
  .text :global([data-break]) {
    border-top: 1px dashed #8a94a6;
  }
  .text :global([data-section]) {
    border-bottom: 1px dashed #8a94a6;
  }
  .text :global(:is(.opaque, .opaque-block)) {
    border-radius: 3px;
    background: #eef1f6;
    color: #3c4657;
    white-space: pre-wrap;
  }
  .text :global(.opaque) {
    padding: 0 4px;
  }
  .text :global(.opaque-block) {
    margin: 0 0 8pt;
    padding: 6px 10px;
    font:
      10pt/1.4 'Segoe UI',
      sans-serif;
  }
  .text :global(.opaque-block::before) {
    display: block;
    color: #657085;
    font-size: 11px;
    content: attr(data-label) ', kept when you save';
  }
  .text :global(.opaque-note) {
    color: #0b57c4;
  }
  .text :global(.found) {
    background: #ffe69a;
  }
  .text :global(.found.current) {
    background: #ffb340;
  }
  .text :global(.image) {
    position: relative;
    display: inline-block;
    text-indent: 0;
  }
  .text :global(.image .handle) {
    display: none;
  }
  .text :global(.image.selected) {
    outline: 2px solid #2b57d9;
  }
  .text :global(.image.selected .handle) {
    position: absolute;
    right: -6px;
    bottom: -6px;
    display: block;
    width: 12px;
    height: 12px;
    border: 2px solid #fff;
    border-radius: 50%;
    background: #2b57d9;
    cursor: nwse-resize;
    touch-action: none;
  }
  .picker {
    display: grid;
    grid-template-columns: repeat(10, 18px);
    gap: 2px;
    padding: 4px;
  }
  .picker button {
    width: 18px;
    height: 18px;
    padding: 0;
    border: 1px solid var(--border-strong);
    border-radius: 2px;
    background: var(--surface);
  }
  .picker .on {
    border-color: var(--accent);
    background: var(--selected);
  }
  .picker-label {
    padding: 4px;
    color: var(--text-2);
    font-size: var(--text-sm);
    text-align: center;
  }
  .numbers {
    display: grid;
    grid-template-columns: auto auto;
    gap: 2px 14px;
    margin: 0 8px;
  }
  .numbers dt {
    color: var(--text-3);
  }
  .numbers dd {
    margin: 0;
    font-weight: 600;
    text-align: right;
  }
  .measure {
    display: flex;
    flex-direction: column;
    gap: 4px;
    width: 84px;
    margin: 0 4px;
    color: var(--text-2);
    font-size: var(--text-sm);
  }
  .wide {
    width: 280px;
  }
  .measure input {
    width: 100%;
    height: 26px;
    padding: 0 8px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--text);
  }
  aside {
    flex: none;
    width: 240px;
    padding: 16px;
    overflow: auto;
    border-left: 1px solid var(--border);
    background: var(--surface-2);
  }
  aside h2 {
    margin-bottom: 12px;
    font-size: var(--text-md);
    font-weight: 600;
  }
</style>
