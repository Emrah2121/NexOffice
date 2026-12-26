<script lang="ts">
  import { app } from '$lib/app.svelte';
  import Button from '$lib/ui/Button.svelte';
  import Dialog from '$lib/ui/Dialog.svelte';
  import Field from '$lib/ui/Field.svelte';
  import type { PdfEditor } from './editor.svelte';

  let { editor }: { editor: PdfEditor } = $props();
  let text = $state('');
  const cancel = () => void app.close(editor.tab);
  function submit() {
    if (!text) return;
    editor.password?.submit(text);
    text = '';
  }
</script>

<Dialog title="Password needed" onclose={cancel} onsubmit={submit}>
  <Field
    label="Password"
    hint={editor.password?.wrong
      ? 'That password is not right. Please try again.'
      : 'This PDF is protected. The password is not stored.'}
  >
    <input type="password" data-autofocus autocomplete="off" bind:value={text} />
  </Field>
  {#snippet footer()}
    <Button onclick={cancel}>Cancel</Button>
    <Button tone="primary" type="submit" disabled={!text}>Open</Button>
  {/snippet}
</Dialog>
