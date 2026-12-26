<script lang="ts">
  import X from '@lucide/svelte/icons/x';
  import Button from '$lib/ui/Button.svelte';
  import ColorPanel from '$lib/ui/ColorPanel.svelte';
  import Field from '$lib/ui/Field.svelte';
  import Popover from '$lib/ui/Popover.svelte';
  import RibbonButton from '$lib/ui/RibbonButton.svelte';
  import { parseArea } from './address';
  import { COLORS, seriesFor } from './charts';
  import type { SheetEditor } from './editor.svelte';
  import type { Chart, ChartKind, SheetObject } from './types';

  let { editor, object }: { editor: SheetEditor; object: SheetObject } = $props();
  const chart = $derived(object.chart as Chart);
  const names = $derived(editor.charts[object.id]?.map((s) => s.name) ?? []);
  const KINDS: [ChartKind, string][] = [
    ['column', 'Column'],
    ['bar', 'Bar'],
    ['line', 'Line'],
    ['area', 'Area'],
    ['pie', 'Pie'],
    ['scatter', 'Scatter'],
  ];
  let range = $state('');
  let problem = $state('');
  let coloring = $state.raw<{ index: number; anchor: HTMLElement } | null>(null);

  async function change(next: Partial<Chart>) {
    await editor.apply({
      do: 'changeChart',
      sheet: editor.index,
      id: object.id,
      chart: { ...chart, ...next },
    });
  }
  async function useRange() {
    const area = parseArea(range);
    if (!area) {
      problem = 'Type a range such as A1:C10.';
      return;
    }
    try {
      const series = await seriesFor(editor.cells, editor.sheet.name, area, chart.kind);
      problem = series.length ? '' : 'There are no numbers in this range.';
      if (series.length) await change({ series });
    } catch (error) {
      editor.fail(error);
    }
  }
</script>

<aside aria-label="Chart settings">
  <header>
    <h2>Chart</h2>
    <RibbonButton icon={X} label="Close" onclick={() => (editor.object = null)} />
  </header>
  {#if object.imported}
    <p class="note">
      This chart comes from another program. Changing it here replaces its original formatting.
    </p>
  {/if}
  <Field label="Type">
    <select value={chart.kind} onchange={(e) => void change({ kind: e.currentTarget.value as ChartKind })}>
      {#each KINDS as [value, label] (value)}<option {value}>{label}</option>{/each}
    </select>
  </Field>
  <Field label="Title">
    <input
      value={chart.title ?? ''}
      placeholder="No title"
      onchange={(e) => void change({ title: e.currentTarget.value.trim() || null })}
    />
  </Field>
  <label class="check">
    <input
      type="checkbox"
      checked={chart.legend}
      onchange={(e) => void change({ legend: e.currentTarget.checked })}
    />
    Show the legend
  </label>
  {#if ['column', 'bar', 'area'].includes(chart.kind)}
    <label class="check">
      <input
        type="checkbox"
        checked={chart.stacked}
        onchange={(e) => void change({ stacked: e.currentTarget.checked })}
      />
      Stack the series
    </label>
  {/if}
  <Field label="Data range" hint={problem || 'Replaces the series with the cells of this range.'}>
    <input bind:value={range} placeholder="A1:C10" onkeydown={(e) => e.key === 'Enter' && void useRange()} />
  </Field>
  <div class="use">
    <Button disabled={!range.trim()} onclick={useRange}>Use range</Button>
    <Button onclick={() => (range = editor.where)}>From selection</Button>
  </div>
  <h3>Series</h3>
  <ul>
    {#each chart.series as s, i (i)}
      <li>
        <button
          type="button"
          class="swatch"
          aria-label="Colour of {names[i] ?? 'series'}"
          disabled={chart.kind === 'pie'}
          style:background={s.color ?? COLORS[i % COLORS.length]}
          onclick={(e) => (coloring = { index: i, anchor: e.currentTarget })}
        ></button>
        <span class="name">{names[i] || s.name || `Series ${i + 1}`}<small>{s.values}</small></span>
        {#if chart.series.length > 1}
          <RibbonButton
            icon={X}
            label="Remove series"
            onclick={() => void change({ series: chart.series.filter((_, n) => n !== i) })}
          />
        {/if}
      </li>
    {/each}
  </ul>
  <Button
    tone="danger"
    onclick={() => {
      void editor.apply({ do: 'deleteObject', sheet: editor.index, id: object.id });
      editor.object = null;
    }}
  >
    Delete chart
  </Button>
</aside>
{#if coloring}
  <Popover anchor={coloring.anchor} align="end" onclose={() => (coloring = null)} label="Series colour">
    <ColorPanel
      value={chart.series[coloring.index]?.color ?? null}
      noneLabel="Automatic"
      onpick={(color) => {
        const at = coloring?.index;
        coloring = null;
        void change({ series: chart.series.map((s, i) => (i === at ? { ...s, color } : s)) });
      }}
    />
  </Popover>
{/if}

<style>
  aside {
    flex: none;
    width: 264px;
    padding: 10px 14px 16px;
    overflow: auto;
    border-left: 1px solid var(--border);
    background: var(--surface);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 8px;
  }
  h2 {
    font: 600 var(--text-lg) / 1.3 var(--font-display);
  }
  h3 {
    margin: 14px 0 6px;
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--text-2);
  }
  .note {
    margin-bottom: 12px;
    padding: 8px 10px;
    border-radius: var(--radius-md);
    background: var(--warning-bg);
    color: var(--warning);
    font-size: var(--text-sm);
  }
  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 10px;
  }
  .use {
    display: flex;
    gap: 6px;
  }
  ul {
    margin: 0 0 14px;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 4px 0;
  }
  .swatch {
    flex: none;
    width: 18px;
    height: 18px;
    padding: 0;
    border: 1px solid rgb(128 128 128 / 35%);
    border-radius: 4px;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  small {
    display: block;
    overflow: hidden;
    color: var(--text-3);
    text-overflow: ellipsis;
  }
</style>
