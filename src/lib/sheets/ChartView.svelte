<script lang="ts">
  import { axisLabels, COLORS, extremes, label, scale } from './charts';
  import type { Chart, SeriesData } from './types';

  interface Props {
    chart: Chart;
    data: SeriesData[];
    width: number;
    height: number;
  }
  let { chart, data, width, height }: Props = $props();
  let hover = $state<{ index: number; x: number; y: number } | null>(null);

  const FONT = 11;
  const chars = (text: string) => text.length * 6;
  const pie = $derived(chart.kind === 'pie');
  const color = (i: number) => chart.series[i]?.color ?? COLORS[i % COLORS.length];
  const title = $derived(chart.title ?? (data.length === 1 ? data[0].name : ''));
  const entries = $derived(
    pie
      ? (data[0]?.values ?? []).map((_, i) => ({
          name: data[0].categories[i] ?? String(i + 1),
          color: COLORS[i % COLORS.length],
        }))
      : data.map((s, i) => ({ name: s.name, color: color(i) })),
  );
  const legend = $derived(chart.legend && (pie || data.length > 1) ? entries.slice(0, 24) : []);
  /** Legend entries, wrapped into lines. */
  const legendRows = $derived.by(() => {
    const rows: (typeof legend)[] = [[]];
    let used = 0;
    for (const entry of legend) {
      const size = Math.min(160, chars(entry.name)) + 28;
      if (used + size > width - 24 && rows[rows.length - 1].length) {
        rows.push([]);
        used = 0;
      }
      rows[rows.length - 1].push(entry);
      used += size;
    }
    return legend.length ? rows.slice(0, 4) : [];
  });
  const top = $derived(title ? 38 : 16);
  const bottom = $derived(height - 10 - legendRows.length * 18);

  const count = $derived(Math.max(0, ...data.map((s) => s.values.length)));
  const names = $derived.by(() => {
    const given = data.find((s) => s.categories.length)?.categories ?? [];
    return Array.from({ length: count }, (_, i) => given[i] ?? String(i + 1));
  });
  const flat = $derived(chart.kind === 'bar');
  const banded = $derived(chart.kind === 'column' || flat);
  const stacked = $derived(chart.stacked && (banded || chart.kind === 'area'));
  const values = $derived.by(() => {
    const [low, high] = extremes(data, stacked);
    const fromZero = banded || chart.kind === 'area' || low > 0;
    return scale(fromZero ? Math.min(0, low) : low, fromZero ? Math.max(0, high) : high, flat ? 5 : 4);
  });
  const valueLabels = $derived(axisLabels(values.ticks));
  const xs = $derived.by(() => {
    const all = data.flatMap((s) => s.values.map((_, i) => s.x[i] ?? i + 1));
    return scale(Math.min(...all), Math.max(...all));
  });

  /** The part with the marks. */
  const plot = $derived.by(() => {
    const widest = flat
      ? Math.min(width * 0.35, Math.max(...names.map(chars), 0))
      : Math.max(...valueLabels.map(chars), 0);
    return { x1: 14 + widest, y1: top, x2: width - 18, y2: Math.max(top + 10, bottom - 22) };
  });
  const span = $derived(values.max - values.min || 1);
  const py = (v: number) => plot.y2 - ((v - values.min) / span) * (plot.y2 - plot.y1);
  const pv = (v: number) => plot.x1 + ((v - values.min) / span) * (plot.x2 - plot.x1);
  const px = (v: number) => plot.x1 + ((v - xs.min) / (xs.max - xs.min || 1)) * (plot.x2 - plot.x1);
  const band = $derived((flat ? plot.y2 - plot.y1 : plot.x2 - plot.x1) / Math.max(1, count));
  const middle = (i: number) => (flat ? plot.y1 : plot.x1) + band * (i + 0.5);
  /** Shows every n-th category, so that labels do not touch. */
  const every = $derived.by(() => {
    if (flat) return Math.max(1, Math.ceil(16 / band));
    const widest = Math.min(90, Math.max(...names.map(chars), 8)) + 8;
    return Math.max(1, Math.ceil(widest / band));
  });
  const short = (text: string, room: number) =>
    chars(text) > room ? `${text.slice(0, Math.max(1, Math.floor(room / 6) - 1))}…` : text;

  /** A bar with rounded corners at the end of the value only. */
  function bar(from: number, to: number, start: number, size: number): string {
    const [a, b] = flat ? [pv(from), pv(to)] : [py(from), py(to)];
    const r = Math.min(4, size / 2, Math.abs(b - a));
    const sign = Math.sign(b - a);
    const [c1, c2] = [start, start + size];
    return flat
      ? `M${a},${c1}H${b - sign * r}Q${b},${c1} ${b},${c1 + r}V${c2 - r}Q${b},${c2} ${b - sign * r},${c2}H${a}Z`
      : `M${c1},${a}V${b - sign * r}Q${c1},${b} ${c1 + r},${b}H${c2 - r}Q${c2},${b} ${c2},${b - sign * r}V${a}Z`;
  }
  const bars = $derived.by(() => {
    if (!banded) return [];
    const out: { path: string; color: string; index: number }[] = [];
    const lanes = stacked ? 1 : data.length;
    const thick = Math.max(1, Math.min(stacked || lanes === 1 ? 56 : 24, (band * 0.76) / lanes - 2));
    const group = lanes * (thick + 2) - 2;
    for (let i = 0; i < count; i++) {
      let [up, down] = [0, 0];
      data.forEach((s, n) => {
        const v = s.values[i];
        if (v === null || v === undefined || v === 0) return;
        const from = stacked ? (v < 0 ? down : up) : Math.max(values.min, Math.min(values.max, 0));
        const start = middle(i) - group / 2 + (stacked ? 0 : n * (thick + 2));
        out.push({ path: bar(from, stacked ? from + v : v, start, thick), color: color(n), index: i });
        if (v < 0) down += v;
        else up += v;
      });
    }
    return out;
  });
  const lines = $derived.by(() => {
    if (chart.kind !== 'line' && chart.kind !== 'area') return [];
    const base = Array.from({ length: count }, () => 0);
    return data.map((s, n) => {
      // A gap in the data is a gap in the line.
      const runs: { x: number; y: number; y0: number }[][] = [[]];
      for (let i = 0; i < count; i++) {
        const v = s.values[i];
        if (v === null || v === undefined) {
          if (runs[runs.length - 1].length) runs.push([]);
          continue;
        }
        const from = stacked ? base[i] : 0;
        if (stacked) base[i] += v;
        runs[runs.length - 1].push({
          x: middle(i),
          y: py(from + v),
          y0: py(Math.max(values.min, Math.min(values.max, from))),
        });
      }
      const drawn = runs.filter((r) => r.length);
      const path = (run: { x: number; y: number }[]) => run.map((p) => `${p.x},${p.y}`).join('L');
      return {
        color: color(n),
        line: drawn.map((r) => `M${path(r)}`).join(''),
        fill: drawn
          .map((r) => `M${path(r)}L${path(r.map((p) => ({ x: p.x, y: p.y0 })).reverse())}Z`)
          .join(''),
        points: count <= 40 ? drawn.flat() : drawn.filter((r) => r.length === 1).flat(),
      };
    });
  });
  const dots = $derived(
    chart.kind === 'scatter'
      ? data.flatMap((s, n) =>
          s.values.flatMap((v, i) =>
            v === null
              ? []
              : [
                  {
                    x: px(s.x[i] ?? i + 1),
                    y: py(v),
                    color: color(n),
                    text: `${label(s.x[i] ?? i + 1)}, ${label(v)}`,
                  },
                ],
          ),
        )
      : [],
  );
  const slices = $derived.by(() => {
    if (!pie) return [];
    const list = (data[0]?.values ?? []).map((v) => Math.max(0, v ?? 0));
    const total = list.reduce((a, b) => a + b, 0);
    if (!total) return [];
    const [cx, cy] = [width / 2, (top + bottom) / 2];
    const r = Math.max(4, Math.min(width / 2 - 20, (bottom - top) / 2 - 8));
    let turn = 0;
    return list.map((v, i) => {
      const [a, b] = [turn, turn + (v / total) * Math.PI * 2];
      turn = b;
      const at = (angle: number, far = r) => `${cx + Math.sin(angle) * far},${cy - Math.cos(angle) * far}`;
      const share = v / total;
      return {
        path:
          share > 0.9999
            ? `M${cx},${cy - r}A${r},${r} 0 1 1 ${cx - 0.01},${cy - r}Z`
            : `M${cx},${cy}L${at(a)}A${r},${r} 0 ${share > 0.5 ? 1 : 0} 1 ${at(b)}Z`,
        color: COLORS[i % COLORS.length],
        share,
        label: at((a + b) / 2, r * 0.68)
          .split(',')
          .map(Number),
      };
    });
  });

  function onpointermove(event: PointerEvent) {
    const box = (event.currentTarget as Element).getBoundingClientRect();
    const x = ((event.clientX - box.left) / box.width) * width;
    const y = ((event.clientY - box.top) / box.height) * height;
    const index = Math.floor(flat ? (y - plot.y1) / band : (x - plot.x1) / band);
    const inside = x >= plot.x1 && x <= plot.x2 && y >= plot.y1 && y <= plot.y2;
    hover =
      !pie && chart.kind !== 'scatter' && inside && index >= 0 && index < count ? { index, x, y } : null;
  }
  const description = $derived(
    `${chart.kind} chart${title ? `: ${title}` : ''}, ${data.map((s) => s.name).join(', ')}`,
  );
</script>

<div class="chart" style:width="{width}px" style:height="{height}px">
  <!-- The pointer only shows values that are also in the cells. -->
  <svg
    viewBox="0 0 {width} {height}"
    {width}
    {height}
    role="img"
    aria-label={description}
    font-size={FONT}
    {onpointermove}
    onpointerleave={() => (hover = null)}
  >
    {#if title}
      <text x={width / 2} y="23" text-anchor="middle" font-size="14" font-weight="600" class="strong">
        {short(title, width * 0.82)}
      </text>
    {/if}
    {#if pie}
      {#each slices as slice, i (i)}
        <path d={slice.path} fill={slice.color} stroke="#fff" stroke-width="2" stroke-linejoin="round">
          <title>{names[i]}: {label(data[0].values[i] ?? 0)} ({(slice.share * 100).toFixed(1)}%)</title>
        </path>
        {#if slice.share >= 0.06}
          <text x={slice.label[0]} y={slice.label[1] + 4} text-anchor="middle" class="on" font-weight="600">
            {Math.round(slice.share * 100)}%
          </text>
        {/if}
      {/each}
    {:else if count}
      {#each values.ticks as tick, i (tick)}
        {#if flat}
          <line x1={pv(tick)} x2={pv(tick)} y1={plot.y1} y2={plot.y2} class={tick === 0 ? 'axis' : 'line'} />
          <text x={pv(tick)} y={plot.y2 + 15} text-anchor="middle">{valueLabels[i]}</text>
        {:else}
          <line x1={plot.x1} x2={plot.x2} y1={py(tick)} y2={py(tick)} class={tick === 0 ? 'axis' : 'line'} />
          <text x={plot.x1 - 6} y={py(tick) + 4} text-anchor="end">{valueLabels[i]}</text>
        {/if}
      {/each}
      {#if chart.kind === 'scatter'}
        {const labels = $derived(axisLabels(xs.ticks))}
        {#each xs.ticks as tick, i (tick)}
          <text x={px(tick)} y={plot.y2 + 15} text-anchor="middle">{labels[i]}</text>
        {/each}
      {:else}
        {#each names as name, i (i)}
          {#if i % every === 0}
            {#if flat}
              <text x={plot.x1 - 6} y={middle(i) + 4} text-anchor="end">{short(name, plot.x1 - 12)}</text>
            {:else}
              <text x={middle(i)} y={plot.y2 + 15} text-anchor="middle">
                {short(name, Math.max(band * every - 6, 20))}
              </text>
            {/if}
          {/if}
        {/each}
      {/if}
      {#if hover}
        {#if flat}
          <rect
            x={plot.x1}
            y={middle(hover.index) - band / 2}
            width={plot.x2 - plot.x1}
            height={band}
            class="band"
          />
        {:else}
          <rect
            x={middle(hover.index) - band / 2}
            y={plot.y1}
            width={band}
            height={plot.y2 - plot.y1}
            class="band"
          />
        {/if}
      {/if}
      {#each bars as b, i (i)}
        <path d={b.path} fill={b.color} stroke={stacked ? '#fff' : 'none'} stroke-width={stacked ? 1.5 : 0} />
      {/each}
      {#each lines as l, i (i)}
        {#if chart.kind === 'area'}<path
            d={l.fill}
            fill={l.color}
            fill-opacity={stacked ? 0.55 : 0.14}
          />{/if}
        <path
          d={l.line}
          fill="none"
          stroke={l.color}
          stroke-width="2"
          stroke-linejoin="round"
          stroke-linecap="round"
        />
        {#if chart.kind === 'line'}
          {#each l.points as p, n (n)}
            <circle cx={p.x} cy={p.y} r="4" fill={l.color} stroke="#fff" stroke-width="1.5" />
          {/each}
        {/if}
      {/each}
      {#each dots as dot, i (i)}
        <circle cx={dot.x} cy={dot.y} r="4.5" fill={dot.color} stroke="#fff" stroke-width="1.5">
          <title>{dot.text}</title>
        </circle>
      {/each}
    {:else}
      <text x={width / 2} y={height / 2} text-anchor="middle">No values to show</text>
    {/if}
    {#each legendRows as row, r (r)}
      {const total = $derived(row.reduce((sum, e) => sum + Math.min(160, chars(e.name)) + 28, 0))}
      {#each row as entry, i (i)}
        {const before = $derived(
          row.slice(0, i).reduce((sum, e) => sum + Math.min(160, chars(e.name)) + 28, 0),
        )}
        <g transform="translate({(width - total) / 2 + before + 6} {bottom + 6 + r * 18})">
          <rect width="10" height="10" y="-1" rx="2.5" fill={entry.color} />
          <text x="15" y="8">{short(entry.name, 160)}</text>
        </g>
      {/each}
    {/each}
  </svg>
  {#if hover}
    <div
      class="tip"
      style:left="{Math.min(hover.x + 12, width - 150)}px"
      style:top="{Math.min(hover.y + 12, height - 24 - data.length * 17)}px"
    >
      <strong>{names[hover.index]}</strong>
      {#each data as s, i (i)}
        <span>
          <i style:background={color(i)}></i>{s.name}<b>
            {s.values[hover.index] === null || s.values[hover.index] === undefined
              ? '–'
              : label(s.values[hover.index] as number)}
          </b>
        </span>
      {/each}
    </div>
  {/if}
</div>

<style>
  /* Charts sit on the paper, which is white in both themes. */
  .chart {
    position: relative;
    background: #fff;
    font-family: 'Segoe UI', sans-serif;
  }
  svg {
    display: block;
  }
  text {
    fill: #595f6b;
    font-variant-numeric: tabular-nums;
  }
  .strong {
    fill: #1b2130;
  }
  .on {
    fill: #fff;
    paint-order: stroke;
    stroke: rgb(0 0 0 / 35%);
    stroke-width: 2px;
  }
  .line {
    stroke: #e4e7ec;
  }
  .axis {
    stroke: #aab1bd;
  }
  .band {
    fill: #1b2130;
    fill-opacity: 0.05;
  }
  .tip {
    position: absolute;
    z-index: 2;
    display: flex;
    flex-direction: column;
    min-width: 110px;
    max-width: 220px;
    padding: 6px 9px;
    border-radius: 6px;
    background: #1b2130;
    color: #fff;
    font-size: 11.5px;
    pointer-events: none;
  }
  .tip span {
    display: flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
  }
  .tip i {
    width: 8px;
    height: 8px;
    border-radius: 2px;
  }
  .tip b {
    margin-left: auto;
    padding-left: 10px;
    font-weight: 600;
  }
</style>
