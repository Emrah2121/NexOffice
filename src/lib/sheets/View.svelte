<script lang="ts">
  import AArrowDown from '@lucide/svelte/icons/a-arrow-down';
  import AArrowUp from '@lucide/svelte/icons/a-arrow-up';
  import AlignCenter from '@lucide/svelte/icons/align-center';
  import AlignLeft from '@lucide/svelte/icons/align-left';
  import AlignRight from '@lucide/svelte/icons/align-right';
  import AlignBottom from '@lucide/svelte/icons/align-vertical-justify-end';
  import AlignMiddle from '@lucide/svelte/icons/align-vertical-justify-center';
  import AlignTop from '@lucide/svelte/icons/align-vertical-justify-start';
  import ArrowDownAZ from '@lucide/svelte/icons/arrow-down-a-z';
  import ArrowUpAZ from '@lucide/svelte/icons/arrow-up-a-z';
  import ArrowUpDown from '@lucide/svelte/icons/arrow-up-down';
  import Baseline from '@lucide/svelte/icons/baseline';
  import Bold from '@lucide/svelte/icons/bold';
  import ChartArea from '@lucide/svelte/icons/chart-area';
  import ChartBar from '@lucide/svelte/icons/chart-bar';
  import ChartColumn from '@lucide/svelte/icons/chart-column';
  import ChartLine from '@lucide/svelte/icons/chart-line';
  import ChartPie from '@lucide/svelte/icons/chart-pie';
  import ChartScatter from '@lucide/svelte/icons/chart-scatter';
  import ClipboardPaste from '@lucide/svelte/icons/clipboard-paste';
  import Copy from '@lucide/svelte/icons/copy';
  import DecimalsLeft from '@lucide/svelte/icons/decimals-arrow-left';
  import DecimalsRight from '@lucide/svelte/icons/decimals-arrow-right';
  import EyeOff from '@lucide/svelte/icons/eye-off';
  import FileCog from '@lucide/svelte/icons/file-cog';
  import Funnel from '@lucide/svelte/icons/funnel';
  import FunnelX from '@lucide/svelte/icons/funnel-x';
  import Grid2x2 from '@lucide/svelte/icons/grid-2x2';
  import Grid3x3 from '@lucide/svelte/icons/grid-3x3';
  import Hash from '@lucide/svelte/icons/hash';
  import IndentDecrease from '@lucide/svelte/icons/indent-decrease';
  import IndentIncrease from '@lucide/svelte/icons/indent-increase';
  import InsertColumn from '@lucide/svelte/icons/between-vertical-start';
  import InsertRow from '@lucide/svelte/icons/between-horizontal-start';
  import Italic from '@lucide/svelte/icons/italic';
  import MoveHorizontal from '@lucide/svelte/icons/move-horizontal';
  import MoveVertical from '@lucide/svelte/icons/move-vertical';
  import PaintBucket from '@lucide/svelte/icons/paint-bucket';
  import Percent from '@lucide/svelte/icons/percent';
  import RemoveFormatting from '@lucide/svelte/icons/remove-formatting';
  import Replace from '@lucide/svelte/icons/replace';
  import Scissors from '@lucide/svelte/icons/scissors';
  import Search from '@lucide/svelte/icons/search';
  import Sigma from '@lucide/svelte/icons/sigma';
  import Snowflake from '@lucide/svelte/icons/snowflake';
  import SquareFunction from '@lucide/svelte/icons/square-function';
  import Strikethrough from '@lucide/svelte/icons/strikethrough';
  import TableCellsMerge from '@lucide/svelte/icons/table-cells-merge';
  import TextWrap from '@lucide/svelte/icons/text-wrap';
  import DeleteColumn from '@lucide/svelte/icons/table-columns-split';
  import DeleteRow from '@lucide/svelte/icons/table-rows-split';
  import Underline from '@lucide/svelte/icons/underline';
  import type { Tab } from '$lib/app.svelte';
  import type { MenuEntry } from '$lib/feedback.svelte';
  import EditorFrame, { type RibbonTab } from '$lib/shell/EditorFrame.svelte';
  import ColorPanel from '$lib/ui/ColorPanel.svelte';
  import Combo from '$lib/ui/Combo.svelte';
  import { FONTS, SIZES } from '$lib/ui/fonts';
  import RibbonButton from '$lib/ui/RibbonButton.svelte';
  import RibbonGroup from '$lib/ui/RibbonGroup.svelte';
  import ZoomControl from '$lib/ui/ZoomControl.svelte';
  import { same } from './address';
  import ChartPanel from './ChartPanel.svelte';
  import { label } from './charts';
  import Dialogs from './Dialogs.svelte';
  import type { SheetEditor } from './editor.svelte';
  import FindBar from './FindBar.svelte';
  import FormulaBar from './FormulaBar.svelte';
  import Grid from './Grid.svelte';
  import { FORMATS, pasteMenu } from './menus';
  import Scrollbar from './Scrollbar.svelte';
  import SheetTabs from './SheetTabs.svelte';
  import type { Border, BorderPatch } from './types';

  let { tab }: { tab: Tab } = $props();
  // The view is rebuilt for each tab, so the editor never changes under it.
  // svelte-ignore state_referenced_locally
  const editor = tab.editor as SheetEditor;
  let openTab = $state('home');

  const style = $derived(editor.style);
  const chart = $derived(editor.sheet.objects.find((o) => o.id === editor.object && o.chart) ?? null);
  const merged = $derived(editor.sheet.merges.some((m) => same(m, editor.area)));
  const tabs: RibbonTab[] = [
    { id: 'home', label: 'Home' },
    { id: 'insert', label: 'Insert' },
    { id: 'formulas', label: 'Formulas' },
    { id: 'data', label: 'Data' },
    { id: 'layout', label: 'Page' },
    { id: 'view', label: 'View' },
  ];
  const fontOptions = $derived(
    [...new Set([style.font, ...FONTS])].map((f) => ({ value: f, label: f, style: `font-family:"${f}"` })),
  );
  const formatOptions = $derived(
    FORMATS.some((f) => f.value === style.format)
      ? FORMATS
      : [{ value: style.format, label: 'Custom' }, ...FORMATS],
  );

  const line =
    (which: BorderPatch['which'], kind: Border['style'] = 'thin') =>
    () =>
      editor.format({ borders: { which, line: { style: kind, color: '#000000' } } });
  const borderMenu = (): MenuEntry[] => [
    { label: 'All borders', run: line('all') },
    { label: 'Outside borders', run: line('outer') },
    { label: 'Thick outside borders', run: line('outer', 'medium') },
    'separator',
    { label: 'Top border', run: line('top') },
    { label: 'Bottom border', run: line('bottom') },
    { label: 'Left border', run: line('left') },
    { label: 'Right border', run: line('right') },
    { label: 'Double bottom border', run: line('bottom', 'double') },
    'separator',
    { label: 'No borders', run: line('none') },
  ];
  const totals = (): MenuEntry[] =>
    (
      [
        ['Sum', 'SUM'],
        ['Average', 'AVERAGE'],
        ['Count numbers', 'COUNT'],
        ['Largest', 'MAX'],
        ['Smallest', 'MIN'],
      ] as const
    ).map(([text, name]) => ({
      label: text,
      shortcut: name === 'SUM' ? 'Alt+=' : undefined,
      run: () => void editor.total(name),
    }));
  const freezeMenu = (): MenuEntry[] => {
    const { row, col } = editor.selection;
    const [rows, cols] = editor.sheet.freeze;
    return [
      {
        label: 'Freeze above and left of the cell',
        disabled: !row && !col,
        run: () => editor.freeze(row, col),
      },
      { label: 'Freeze first row', checked: rows === 1 && !cols, run: () => editor.freeze(1, 0) },
      { label: 'Freeze first column', checked: cols === 1 && !rows, run: () => editor.freeze(0, 1) },
      'separator',
      { label: 'Unfreeze', disabled: !rows && !cols, run: () => editor.freeze(0, 0) },
    ];
  };
  const hideMenu = (): MenuEntry[] => [
    { label: 'Hide rows', run: () => editor.hide(true, true) },
    { label: 'Hide columns', run: () => editor.hide(false, true) },
    { label: 'Show hidden rows', run: () => editor.hide(true, false) },
    { label: 'Show hidden columns', run: () => editor.hide(false, false) },
  ];
  const clearMenu = (): MenuEntry[] => [
    { label: 'Clear formatting', run: () => editor.clear('formats') },
    { label: 'Clear contents', shortcut: 'Del', run: () => editor.clear('contents') },
    { label: 'Clear everything', run: () => editor.clear('all') },
  ];
  const page = $derived(editor.sheet.page);
  const setPage = (change: Partial<typeof page>) =>
    void editor.apply({ do: 'pageSetup', sheet: editor.index, page: { ...page, ...change } });
</script>

<EditorFrame
  {tab}
  {tabs}
  bind:current={openTab}
  history={{
    undo: editor.undo,
    redo: editor.redo,
    canUndo: editor.canUndo !== null,
    canRedo: editor.canRedo !== null,
  }}
>
  {#snippet ribbon(current: string)}
    {#if current === 'home'}
      <RibbonGroup label="Clipboard" rows>
        <div class="row">
          <RibbonButton icon={ClipboardPaste} label="Paste" menu={() => pasteMenu(editor)} />
        </div>
        <div class="row">
          <RibbonButton
            icon={Scissors}
            label="Cut"
            shortcut="Ctrl+X"
            onclick={() => void editor.copy(true)}
          />
          <RibbonButton icon={Copy} label="Copy" shortcut="Ctrl+C" onclick={() => void editor.copy()} />
        </div>
      </RibbonGroup>
      <RibbonGroup label="Font" rows>
        <div class="row">
          <Combo
            label="Font"
            value={style.font}
            options={fontOptions}
            width={140}
            editable
            onchange={(font) => editor.format({ font })}
          />
          <Combo
            label="Font size"
            value={String(style.size)}
            options={SIZES.map((s) => ({ value: String(s), label: String(s) }))}
            width={58}
            editable
            onchange={(v) => {
              const size = parseFloat(v.replace(',', '.'));
              if (size >= 1 && size <= 409) editor.format({ size });
            }}
          />
          <RibbonButton icon={AArrowUp} label="Larger text" onclick={() => editor.stepSize(1)} />
          <RibbonButton icon={AArrowDown} label="Smaller text" onclick={() => editor.stepSize(-1)} />
        </div>
        <div class="row">
          <RibbonButton
            icon={Bold}
            label="Bold"
            shortcut="Ctrl+B"
            active={style.bold}
            onclick={() => editor.toggle('bold')}
          />
          <RibbonButton
            icon={Italic}
            label="Italic"
            shortcut="Ctrl+I"
            active={style.italic}
            onclick={() => editor.toggle('italic')}
          />
          <RibbonButton
            icon={Underline}
            label="Underline"
            shortcut="Ctrl+U"
            active={style.underline}
            onclick={() => editor.toggle('underline')}
          />
          <RibbonButton
            icon={Strikethrough}
            label="Strikethrough"
            active={style.strike}
            onclick={() => editor.toggle('strike')}
          />
          <RibbonButton icon={Grid2x2} label="Borders" menu={borderMenu} />
          <RibbonButton icon={PaintBucket} label="Fill colour">
            {#snippet panel(close: () => void)}
              <ColorPanel
                value={style.fill}
                noneLabel="No fill"
                onpick={(fill) => (close(), editor.format({ fill }))}
              />
            {/snippet}
          </RibbonButton>
          <RibbonButton icon={Baseline} label="Text colour">
            {#snippet panel(close: () => void)}
              <ColorPanel
                value={style.color}
                noneLabel="Automatic"
                onpick={(color) => (close(), editor.format({ color }))}
              />
            {/snippet}
          </RibbonButton>
          <RibbonButton icon={RemoveFormatting} label="Clear" menu={clearMenu} />
        </div>
      </RibbonGroup>
      <RibbonGroup label="Alignment" rows>
        <div class="row">
          <RibbonButton
            icon={AlignTop}
            label="Align top"
            active={style.valign === 'top'}
            onclick={() => editor.format({ valign: 'top' })}
          />
          <RibbonButton
            icon={AlignMiddle}
            label="Align middle"
            active={style.valign === 'center'}
            onclick={() => editor.format({ valign: 'center' })}
          />
          <RibbonButton
            icon={AlignBottom}
            label="Align bottom"
            active={style.valign === 'bottom'}
            onclick={() => editor.format({ valign: 'bottom' })}
          />
          <RibbonButton
            icon={TextWrap}
            label="Wrap text"
            active={style.wrap}
            onclick={() => editor.toggle('wrap')}
          />
          <RibbonButton
            icon={TableCellsMerge}
            label={merged ? 'Unmerge cells' : 'Merge cells'}
            active={merged}
            onclick={() => editor.merge()}
          />
        </div>
        <div class="row">
          {#each [['left', AlignLeft, 'Align left'], ['center', AlignCenter, 'Centre'], ['right', AlignRight, 'Align right']] as const as [align, icon, text] (align)}
            <RibbonButton
              {icon}
              label={text}
              active={style.align === align}
              onclick={() => editor.format({ align: style.align === align ? null : align })}
            />
          {/each}
          <RibbonButton
            icon={IndentDecrease}
            label="Decrease indent"
            disabled={!style.indent}
            onclick={() => editor.format({ indent: style.indent - 1 })}
          />
          <RibbonButton
            icon={IndentIncrease}
            label="Increase indent"
            disabled={style.indent >= 15}
            onclick={() => editor.format({ indent: style.indent + 1 })}
          />
        </div>
      </RibbonGroup>
      <RibbonGroup label="Number" rows>
        <div class="row">
          <Combo
            label="Number format"
            value={style.format}
            options={formatOptions}
            width={148}
            onchange={(format) => editor.format({ format })}
          />
        </div>
        <div class="row">
          <RibbonButton
            icon={Percent}
            label="Percent"
            active={style.format.endsWith('%')}
            onclick={() => editor.format({ format: '0%' })}
          />
          <RibbonButton icon={DecimalsRight} label="More decimals" onclick={() => editor.stepDecimals(1)} />
          <RibbonButton icon={DecimalsLeft} label="Fewer decimals" onclick={() => editor.stepDecimals(-1)} />
          <RibbonButton
            icon={Hash}
            label="More number formats"
            shortcut="Ctrl+1"
            onclick={() => (editor.dialog = 'format')}
          />
        </div>
      </RibbonGroup>
      <RibbonGroup label="Cells" rows>
        <div class="row">
          <RibbonButton icon={InsertRow} label="Insert rows" onclick={() => editor.insert(true)} />
          <RibbonButton icon={InsertColumn} label="Insert columns" onclick={() => editor.insert(false)} />
        </div>
        <div class="row">
          <RibbonButton icon={DeleteRow} label="Delete rows" onclick={() => editor.remove(true)} />
          <RibbonButton icon={DeleteColumn} label="Delete columns" onclick={() => editor.remove(false)} />
        </div>
      </RibbonGroup>
      <RibbonGroup label="Editing" rows>
        <div class="row">
          <RibbonButton icon={Sigma} label="Total" showLabel menu={totals} />
          <RibbonButton
            icon={Funnel}
            label="Filter"
            active={editor.sheet.filter !== null}
            onclick={() => void editor.toggleFilter()}
          />
        </div>
        <div class="row">
          <RibbonButton
            icon={ArrowDownAZ}
            label="Sort smallest first"
            onclick={() => void editor.sort(false)}
          />
          <RibbonButton icon={ArrowUpAZ} label="Sort largest first" onclick={() => void editor.sort(true)} />
          <RibbonButton
            icon={Search}
            label="Find"
            shortcut="Ctrl+F"
            onclick={() => ((editor.findOpen = true), (editor.replaceOpen = false))}
          />
        </div>
      </RibbonGroup>
    {:else if current === 'insert'}
      <RibbonGroup label="Charts">
        <RibbonButton
          large
          icon={ChartColumn}
          label="Column"
          onclick={() => void editor.addChart('column')}
        />
        <RibbonButton large icon={ChartBar} label="Bar" onclick={() => void editor.addChart('bar')} />
        <RibbonButton large icon={ChartLine} label="Line" onclick={() => void editor.addChart('line')} />
        <RibbonButton large icon={ChartArea} label="Area" onclick={() => void editor.addChart('area')} />
        <RibbonButton large icon={ChartPie} label="Pie" onclick={() => void editor.addChart('pie')} />
        <RibbonButton
          large
          icon={ChartScatter}
          label="Scatter"
          onclick={() => void editor.addChart('scatter')}
        />
      </RibbonGroup>
      <RibbonGroup label="Cells">
        <RibbonButton large icon={InsertRow} label="Rows" onclick={() => editor.insert(true)} />
        <RibbonButton large icon={InsertColumn} label="Columns" onclick={() => editor.insert(false)} />
      </RibbonGroup>
      <RibbonGroup label="Formulas">
        <RibbonButton
          large
          icon={SquareFunction}
          label="Function"
          shortcut="Shift+F3"
          onclick={() => (editor.dialog = 'function')}
        />
      </RibbonGroup>
    {:else if current === 'formulas'}
      <RibbonGroup label="Functions">
        <RibbonButton large icon={Sigma} label="Total" menu={totals} />
        <RibbonButton
          large
          icon={SquareFunction}
          label="Function"
          shortcut="Shift+F3"
          onclick={() => (editor.dialog = 'function')}
        />
      </RibbonGroup>
    {:else if current === 'data'}
      <RibbonGroup label="Sort">
        <RibbonButton
          large
          icon={ArrowDownAZ}
          label="Smallest first"
          onclick={() => void editor.sort(false)}
        />
        <RibbonButton large icon={ArrowUpAZ} label="Largest first" onclick={() => void editor.sort(true)} />
        <RibbonButton large icon={ArrowUpDown} label="Sort by…" onclick={() => (editor.dialog = 'sort')} />
      </RibbonGroup>
      <RibbonGroup label="Filter">
        <RibbonButton
          large
          icon={Funnel}
          label="Filter"
          shortcut="Ctrl+Shift+L"
          active={editor.sheet.filter !== null}
          onclick={() => void editor.toggleFilter()}
        />
        <RibbonButton
          large
          icon={FunnelX}
          label="Show all"
          disabled={!editor.sheet.filter?.active.length}
          onclick={async () => {
            for (const col of editor.sheet.filter?.active ?? []) {
              await editor.apply({ do: 'filterColumn', sheet: editor.index, col, visible: null });
            }
          }}
        />
      </RibbonGroup>
      <RibbonGroup label="Find">
        <RibbonButton
          large
          icon={Search}
          label="Find"
          shortcut="Ctrl+F"
          onclick={() => ((editor.findOpen = true), (editor.replaceOpen = false))}
        />
        <RibbonButton
          large
          icon={Replace}
          label="Replace"
          shortcut="Ctrl+H"
          onclick={() => ((editor.findOpen = true), (editor.replaceOpen = true))}
        />
      </RibbonGroup>
    {:else if current === 'layout'}
      <RibbonGroup label="Page">
        <RibbonButton large icon={FileCog} label="Page setup" onclick={() => (editor.dialog = 'page')} />
        <RibbonButton
          large
          icon={MoveHorizontal}
          label="Landscape"
          active={page.landscape}
          onclick={() => setPage({ landscape: !page.landscape })}
        />
        <RibbonButton
          large
          icon={TextWrap}
          label="Fit columns"
          active={page.fitWidth}
          onclick={() => setPage({ fitWidth: !page.fitWidth })}
        />
      </RibbonGroup>
      <RibbonGroup label="Print">
        <RibbonButton
          large
          icon={Grid3x3}
          label="Gridlines"
          active={page.gridLines}
          onclick={() => setPage({ gridLines: !page.gridLines })}
        />
        <RibbonButton
          large
          icon={Hash}
          label="Headings"
          active={page.headings}
          onclick={() => setPage({ headings: !page.headings })}
        />
      </RibbonGroup>
    {:else if current === 'view'}
      <RibbonGroup label="Panes">
        <RibbonButton
          large
          icon={Snowflake}
          label="Freeze"
          active={editor.sheet.freeze.some(Boolean)}
          menu={freezeMenu}
        />
        <RibbonButton
          large
          icon={Grid3x3}
          label="Gridlines"
          active={editor.sheet.gridLines}
          onclick={() =>
            void editor.apply({ do: 'gridLines', sheet: editor.index, visible: !editor.sheet.gridLines })}
        />
      </RibbonGroup>
      <RibbonGroup label="Sizes">
        <RibbonButton
          large
          icon={MoveVertical}
          label="Row height"
          onclick={() => (editor.dialog = 'height')}
        />
        <RibbonButton
          large
          icon={MoveHorizontal}
          label="Column width"
          onclick={() => (editor.dialog = 'width')}
        />
        <RibbonButton large icon={EyeOff} label="Hide" menu={hideMenu} />
      </RibbonGroup>
    {/if}
  {/snippet}

  <div class="book">
    <FormulaBar {editor} />
    <Grid {editor} />
    {#if editor.findOpen}<FindBar {editor} />{/if}
    <div class="under">
      <SheetTabs {editor} />
      <div class="across">
        <Scrollbar
          value={editor.scroll.x}
          view={editor.view().width}
          total={editor.extent.x}
          onchange={(v) => editor.scrollTo(v, editor.scroll.y)}
        />
      </div>
    </div>
  </div>

  {#snippet panel()}
    {#if chart}{#key chart.id}<ChartPanel {editor} object={chart} />{/key}{/if}
  {/snippet}
  {#snippet status()}
    <span>{editor.draft ? 'Typing' : 'Ready'}</span>
    {#if editor.stats && editor.stats.filled > 1}
      <span class="push stats" aria-live="polite">
        {#if editor.stats.numbers > 0}
          <span>Average <b>{label(editor.stats.sum / editor.stats.numbers)}</b></span>
          <span>Smallest <b>{label(editor.stats.min)}</b></span>
          <span>Largest <b>{label(editor.stats.max)}</b></span>
        {/if}
        <span>Count <b>{label(editor.stats.filled)}</b></span>
        {#if editor.stats.numbers > 0}<span>Sum <b>{label(editor.stats.sum)}</b></span>{/if}
      </span>
    {:else}
      <span class="push"></span>
    {/if}
    <ZoomControl value={editor.zoom} onchange={(v) => (editor.zoom = v)} />
  {/snippet}
</EditorFrame>
<Dialogs {editor} />

<style>
  .book {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .under {
    display: flex;
    flex: none;
    align-items: center;
    height: 30px;
    border-top: 1px solid var(--border);
    background: var(--surface-2);
  }
  .across {
    flex: 1;
    min-width: 100px;
    padding-right: 14px;
  }
  .stats {
    display: flex;
    gap: 16px;
  }
  .stats b {
    font-weight: 600;
    color: var(--text);
  }
</style>
