<script lang="ts">
  import { onMount } from 'svelte';
  import type { TextSession } from './session';

  let { session }: { session: TextSession } = $props();
  let place: HTMLDivElement;

  onMount(() => {
    session.mount(place);
    return () => session.unmount();
  });
</script>

<div bind:this={place} class="place"></div>

<style>
  .place {
    cursor: text;
  }
  .place :global(.ProseMirror) {
    min-width: 2px;
    outline: none;
    user-select: text;
    white-space: break-spaces;
  }
</style>
