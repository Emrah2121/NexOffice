<script lang="ts">
  import { tick } from 'svelte';
  import Button from '$lib/ui/Button.svelte';
  import Dialog from '$lib/ui/Dialog.svelte';
  import Field from '$lib/ui/Field.svelte';
  import type { SlidesEditor } from './editor.svelte';

  let { editor }: { editor: SlidesEditor } = $props();
  // The dialog lives only while the text is being edited.
  // svelte-ignore state_referenced_locally
  const session = editor.text!;
  const range = session.linkRange();
  let href = $state(range.href);
  let label = $state(session.state.doc.textBetween(range.from, range.to, ' '));
  const fresh = range.from === range.to;
  const address = $derived.by(() => {
    const text = href.trim();
    if (/^(https?:\/\/|mailto:)\S+$/i.test(text)) return text;
    if (/^\S+@\S+\.\S+$/.test(text)) return `mailto:${text}`;
    return /^[^\s:/]+\.[^\s:]+(\/\S*)?$/.test(text) ? `https://${text}` : null;
  });
  /** The text can only take the keyboard back once the dialog is gone. */
  async function close() {
    editor.linkOpen = false;
    await tick();
    session.view?.focus();
  }
  function apply() {
    if (!address) return;
    session.setLink(address, label.trim());
    void close();
  }
</script>

<Dialog title="Link" onclose={close} onsubmit={apply}>
  <Field label="Address" hint="A web or email address.">
    <input data-autofocus bind:value={href} placeholder="https://" />
  </Field>
  {#if fresh}
    <Field label="Text to show"><input bind:value={label} /></Field>
  {/if}
  {#snippet footer()}
    {#if range.href}
      <Button onclick={() => (session.setLink(null, ''), void close())}>Remove link</Button>
    {/if}
    <Button onclick={close}>Cancel</Button>
    <Button tone="primary" type="submit" disabled={!address}>Apply</Button>
  {/snippet}
</Dialog>
