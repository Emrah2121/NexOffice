<script lang="ts">
  import '../../styles/pdf.css';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronUp from '@lucide/svelte/icons/chevron-up';
  import Files from '@lucide/svelte/icons/files';
  import Fullscreen from '@lucide/svelte/icons/fullscreen';
  import ListTree from '@lucide/svelte/icons/list-tree';
  import Printer from '@lucide/svelte/icons/printer';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
  import RotateCw from '@lucide/svelte/icons/rotate-cw';
  import SaveAll from '@lucide/svelte/icons/save-all';
  import Search from '@lucide/svelte/icons/search';
  import StretchHorizontal from '@lucide/svelte/icons/stretch-horizontal';
  import { app, type Tab } from '$lib/app.svelte';
  import { feedback } from '$lib/feedback.svelte';
  import EditorFrame from '$lib/shell/EditorFrame.svelte';
  import RibbonButton from '$lib/ui/RibbonButton.svelte';
  import RibbonGroup from '$lib/ui/RibbonGroup.svelte';
  import ZoomControl from '$lib/ui/ZoomControl.svelte';
  import { isNotch, zoomAround } from '$lib/ui/zoom';
  import type { PdfEditor } from './editor.svelte';
  import FindBar from './FindBar.svelte';
  import PasswordDialog from './PasswordDialog.svelte';
  import PrintDialog from './PrintDialog.svelte';
  import Thumbs from './Thumbs.svelte';
  import { Viewer } from './viewer';

  let { tab }: { tab: Tab } = $props();
  // The view is rebuilt for each tab, so the editor never changes under it.
  // svelte-ignore state_referenced_locally
  const editor = tab.editor as PdfEditor;
  let container: HTMLDivElement;
  const off = $derived(!editor.doc);

  $effect(() => {
    const { doc } = editor;
    if (!doc) return;
    const viewer = new Viewer(editor, doc, container);
    editor.viewer = viewer;
    container.focus({ preventScroll: true });
    return () => {
      editor.viewer = null;
      viewer.close();
    };
  });

  function onwheel(event: WheelEvent) {
    if (!event.ctrlKey) return;
    event.preventDefault();
    const { viewer } = editor;
    const page =
      (event.target as Element).closest<HTMLElement>('.page') ??
      container.querySelector<HTMLElement>(`.page[data-page-number="${editor.page}"]`);
    if (!viewer || !page) return;
    const notch = event.deltaY > 0 ? 1 / 1.1 : 1.1;
    const factor = isNotch(event) ? notch : Math.exp(-event.deltaY / 100);
    void zoomAround(event, container, page, () => viewer.zoomBy(factor));
  }
  /** Links never load inside NexOffice. Jumps within the document are left to the viewer. */
  function onlink(event: MouseEvent) {
    const link = (event.target as Element).closest?.('a[href]');
    if (!link) return;
    const href = link.getAttribute('href') ?? '';
    if (href === '' || href.startsWith('#')) {
      if (event.type === 'auxclick') event.preventDefault();
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    editor.openLink(href);
  }
  function oncopy(event: ClipboardEvent) {
    const { viewer } = editor;
    // Text that is only partly selected is copied by the text layer itself.
    if (!viewer?.allSelected) return;
    event.preventDefault();
    event.stopPropagation();
    void copyAll(viewer);
  }
  async function copyAll(viewer: Viewer) {
    try {
      const text = await viewer.allText();
      if (text === null) return;
      await navigator.clipboard.writeText(text);
      feedback.toast('Copied the text of all pages', 'success');
    } catch (error) {
      app.fail(error);
    }
  }
  function onkeydown(event: KeyboardEvent) {
    if (event.ctrlKey && event.code === 'KeyA') {
      event.preventDefault();
      editor.viewer?.selectAll();
    } else if (event.ctrlKey || event.altKey) return;
    else if (event.key === 'ArrowRight') editor.go(editor.page + 1);
    else if (event.key === 'ArrowLeft') editor.go(editor.page - 1);
  }
</script>

{#snippet pageField()}
  <input
    class="number"
    aria-label="Page number"
    inputmode="numeric"
    value={editor.page}
    disabled={off}
    onfocus={(e) => e.currentTarget.select()}
    onkeydown={(e) => e.key === 'Enter' && container.focus()}
    onchange={(e) => {
      editor.go(parseInt(e.currentTarget.value, 10));
      e.currentTarget.value = String(editor.page);
    }}
  />
{/snippet}

<EditorFrame {tab} tabs={[{ id: 'home', label: 'Read' }]}>
  {#snippet ribbon()}
    <RibbonGroup label="Panels">
      <RibbonButton
        large
        icon={Files}
        label="Pages"
        active={editor.side === 'pages'}
        onclick={() => (editor.side = editor.side === 'pages' ? null : 'pages')}
      />
      <RibbonButton
        large
        icon={ListTree}
        label="Contents"
        active={editor.side === 'contents'}
        disabled={!editor.headings.length}
        onclick={() => (editor.side = editor.side === 'contents' ? null : 'contents')}
      />
    </RibbonGroup>
    <RibbonGroup label="Go to">
      <RibbonButton
        icon={ChevronUp}
        label="Previous page"
        disabled={off || editor.page <= 1}
        onclick={() => editor.go(editor.page - 1)}
      />
      {@render pageField()}
      <span class="of">of {editor.count}</span>
      <RibbonButton
        icon={ChevronDown}
        label="Next page"
        disabled={off || editor.page >= editor.count}
        onclick={() => editor.go(editor.page + 1)}
      />
    </RibbonGroup>
    <RibbonGroup label="View">
      <RibbonButton
        large
        icon={StretchHorizontal}
        label="Fit width"
        shortcut="Ctrl+2"
        active={editor.fit === 'page-width'}
        disabled={off}
        onclick={() => editor.setFit('page-width')}
      />
      <RibbonButton
        large
        icon={Fullscreen}
        label="Fit page"
        shortcut="Ctrl+0"
        active={editor.fit === 'page-fit'}
        disabled={off}
        onclick={() => editor.setFit('page-fit')}
      />
      <RibbonButton
        large
        icon={RotateCcw}
        label="Rotate left"
        disabled={off}
        onclick={() => editor.rotate(-90)}
      />
      <RibbonButton
        large
        icon={RotateCw}
        label="Rotate right"
        disabled={off}
        onclick={() => editor.rotate(90)}
      />
    </RibbonGroup>
    <RibbonGroup label="Document">
      <RibbonButton
        large
        icon={Search}
        label="Find"
        shortcut="Ctrl+F"
        active={editor.findOpen}
        disabled={off}
        onclick={() => (editor.findOpen = !editor.findOpen)}
      />
      <RibbonButton
        large
        icon={SaveAll}
        label="Save a copy"
        shortcut="Ctrl+Shift+S"
        onclick={() => void app.saveCopy(tab)}
      />
      <RibbonButton
        large
        icon={Printer}
        label="Print"
        shortcut="Ctrl+P"
        disabled={off}
        onclick={() => void app.print(tab)}
      />
    </RibbonGroup>
  {/snippet}

  <div class="split">
    {#if editor.side && editor.doc}
      <aside aria-label={editor.side === 'pages' ? 'Pages' : 'Contents'}>
        {#if editor.side === 'contents' && editor.headings.length}
          <div class="contents">
            {#each editor.headings as heading, i (i)}
              <button
                type="button"
                style:padding-left="{10 + heading.level * 14}px"
                onclick={() => editor.follow(heading)}
              >
                {heading.title}
              </button>
            {/each}
          </div>
        {:else}
          <Thumbs {editor} />
        {/if}
      </aside>
    {/if}
    <div class="stage">
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div
        class="container"
        bind:this={container}
        role="document"
        aria-label="Document"
        tabindex="0"
        {onwheel}
        {onkeydown}
        oncopycapture={oncopy}
        oncontextmenu={(e) =>
          feedback.openMenu(e, [
            {
              label: 'Copy',
              shortcut: 'Ctrl+C',
              disabled: document.getSelection()?.isCollapsed !== false,
              run: () => void document.execCommand('copy'),
            },
            {
              label: 'Select all',
              shortcut: 'Ctrl+A',
              run: () => {
                container.focus();
                editor.viewer?.selectAll();
              },
            },
            'separator',
            { label: 'Previous page', disabled: editor.page <= 1, run: () => editor.go(editor.page - 1) },
            {
              label: 'Next page',
              disabled: editor.page >= editor.count,
              run: () => editor.go(editor.page + 1),
            },
          ])}
        onclickcapture={onlink}
        onauxclickcapture={onlink}
      >
        <div class="pdfViewer"></div>
      </div>
      {#if editor.findOpen && editor.doc}
        <FindBar
          {editor}
          onclose={() => {
            editor.findOpen = false;
            container.focus();
          }}
        />
      {/if}
    </div>
  </div>
  {#if editor.password}<PasswordDialog {editor} />{/if}
  {#if editor.asking}<PrintDialog {editor} />{/if}

  {#snippet status()}
    <span>{editor.count ? `Page ${editor.page} of ${editor.count}` : ''}</span>
    <span class="push"></span>
    <ZoomControl value={editor.scale} min={0.1} max={5} onchange={(z) => editor.setScale(z)} />
  {/snippet}
</EditorFrame>

<style>
  .split {
    position: absolute;
    inset: 0;
    display: flex;
  }
  aside {
    flex: none;
    width: 176px;
    border-right: 1px solid var(--border);
    background: var(--surface);
  }
  .contents {
    height: 100%;
    padding: 6px;
    overflow: auto;
  }
  .contents button {
    display: block;
    width: 100%;
    padding: 5px 8px;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    text-align: left;
  }
  .contents button:hover {
    background: var(--hover);
  }
  .stage {
    position: relative;
    flex: 1;
    min-width: 0;
    background: var(--bg);
  }
  .container {
    position: absolute;
    inset: 0;
    overflow: auto;
    user-select: text;
  }
  .number {
    width: 48px;
    height: 28px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
    background: var(--surface);
    text-align: center;
  }
  .of {
    padding: 0 6px;
    color: var(--text-2);
    white-space: nowrap;
  }
</style>
