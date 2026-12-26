<script lang="ts">
  import Minus from '@lucide/svelte/icons/minus';
  import Plus from '@lucide/svelte/icons/plus';

  interface Props {
    /** 1 is 100%. */
    value: number;
    min?: number;
    max?: number;
    onchange: (value: number) => void;
  }
  let { value, min = 0.25, max = 4, onchange }: Props = $props();
  const set = (v: number) => onchange(Math.min(max, Math.max(min, Math.round(v * 100) / 100)));
</script>

<div class="zoom" role="group" aria-label="Zoom">
  <button type="button" aria-label="Zoom out" data-tip="Zoom out" onclick={() => set(value - 0.1)}>
    <Minus size={13} />
  </button>
  <input
    type="range"
    aria-label="Zoom level"
    {min}
    max={Math.min(max, 2)}
    step="0.05"
    {value}
    oninput={(e) => set(Number(e.currentTarget.value))}
  />
  <button type="button" aria-label="Zoom in" data-tip="Zoom in" onclick={() => set(value + 0.1)}>
    <Plus size={13} />
  </button>
  <button type="button" class="level" data-tip="Reset to 100%" onclick={() => set(1)}>
    {Math.round(value * 100)}%
  </button>
</div>

<style>
  .zoom {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  button {
    display: grid;
    place-items: center;
    height: 20px;
    min-width: 20px;
    padding: 0 3px;
    border: 0;
    border-radius: 3px;
    background: none;
  }
  button:hover {
    background: var(--hover);
  }
  .level {
    min-width: 42px;
    font-variant-numeric: tabular-nums;
  }
  input {
    width: 96px;
    height: 14px;
    accent-color: var(--text-3);
  }
</style>
