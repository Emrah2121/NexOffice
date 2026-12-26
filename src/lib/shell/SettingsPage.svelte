<script lang="ts">
  import { app } from '$lib/app.svelte';
  import { asError, ipc } from '$lib/ipc';
  import { feedback } from '$lib/feedback.svelte';
  import { settings, type ThemeChoice } from '$lib/settings.svelte';
  import Button from '$lib/ui/Button.svelte';

  const THEMES: { id: ThemeChoice; label: string }[] = [
    { id: 'light', label: 'Light' },
    { id: 'dark', label: 'Dark' },
    { id: 'system', label: 'Same as Windows' },
  ];

  async function clear() {
    try {
      await ipc.recentClear();
      await app.refreshRecent();
      feedback.toast('Recent list cleared. Pinned files stay.', 'success');
    } catch (error) {
      feedback.toast(asError(error).message, 'error');
    }
  }

  async function licences() {
    try {
      await ipc.showLicences();
    } catch (error) {
      feedback.toast(asError(error).message, 'error');
    }
  }
</script>

<div class="page">
  <h1>Settings</h1>
  <section>
    <div>
      <h2 id="theme-label">Theme</h2>
      <p>Documents always show on white paper.</p>
    </div>
    <div class="segments" role="radiogroup" aria-labelledby="theme-label">
      {#each THEMES as theme (theme.id)}
        <button
          type="button"
          role="radio"
          aria-checked={settings.values.theme === theme.id}
          onclick={() => settings.set('theme', theme.id)}
        >
          {theme.label}
        </button>
      {/each}
    </div>
  </section>
  <section>
    <div>
      <h2 id="recovery-label">Recovery copies</h2>
      <p>
        Unsaved work is copied to a private folder on this computer, in case NexOffice closes unexpectedly.
      </p>
    </div>
    <select
      aria-labelledby="recovery-label"
      value={String(settings.values.recoverySeconds)}
      onchange={(e) => {
        settings.set('recoverySeconds', Number(e.currentTarget.value));
        app.scheduleSnapshots();
      }}
    >
      <option value="15">Every 15 seconds</option>
      <option value="30">Every 30 seconds</option>
      <option value="120">Every 2 minutes</option>
      <option value="0">Off</option>
    </select>
  </section>
  <section>
    <div>
      <h2 id="spell-label">Check spelling</h2>
      <p>Uses the languages installed in Windows.</p>
    </div>
    <input
      type="checkbox"
      role="switch"
      aria-labelledby="spell-label"
      checked={settings.values.spellcheck}
      onchange={(e) => settings.set('spellcheck', e.currentTarget.checked)}
    />
  </section>
  <section>
    <div>
      <h2>Recent files</h2>
      <p>The list is stored only on this computer.</p>
    </div>
    <Button onclick={clear} disabled={!app.recent.some((f) => !f.pinned)}>Clear list</Button>
  </section>
  <section>
    <div>
      <h2>Open-source licences</h2>
      <p>NexOffice is built with open-source libraries.</p>
    </div>
    <Button onclick={licences}>Show licences</Button>
  </section>
  <p class="about">NexOffice {app.version}. Works offline. Your files are never uploaded.</p>
</div>

<style>
  .page {
    max-width: 720px;
  }
  h1 {
    margin-bottom: 16px;
    font: 600 var(--text-xl) / 1.3 var(--font-display);
  }
  section {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 32px;
    padding: 16px 0;
    border-top: 1px solid var(--border);
  }
  h2 {
    font-size: var(--text-md);
    font-weight: 600;
  }
  p {
    color: var(--text-3);
    font-size: var(--text-sm);
  }
  .segments {
    display: flex;
    flex: none;
    padding: 2px;
    border-radius: var(--radius-md);
    background: var(--surface-3);
  }
  .segments button {
    height: 28px;
    padding: 0 12px;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
  }
  .segments [aria-checked='true'] {
    background: var(--surface);
    box-shadow: var(--shadow-1);
    font-weight: 600;
  }
  select {
    height: 32px;
    padding: 0 8px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--surface);
  }
  input[type='checkbox'] {
    width: 18px;
    height: 18px;
    accent-color: var(--accent);
  }
  .about {
    padding-top: 20px;
    border-top: 1px solid var(--border);
  }
</style>
