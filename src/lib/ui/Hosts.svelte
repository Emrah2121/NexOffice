<script lang="ts">
  import CircleAlert from '@lucide/svelte/icons/circle-alert';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import Info from '@lucide/svelte/icons/info';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import X from '@lucide/svelte/icons/x';
  import { feedback } from '$lib/feedback.svelte';
  import Button from './Button.svelte';
  import Dialog from './Dialog.svelte';
  import MenuList from './MenuList.svelte';

  const ICONS = { info: Info, success: CircleCheck, warning: TriangleAlert, error: CircleAlert };
  let menuPanel = $state<HTMLDivElement>();
  let tip = $state<{ text: string; x: number; y: number } | null>(null);
  let tipTimer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    const menu = feedback.menu;
    if (!menu || !menuPanel) return;
    const panel = menuPanel;
    panel.showPopover?.();
    const { width, height } = panel.getBoundingClientRect();
    panel.style.left = `${Math.max(4, Math.min(menu.x, innerWidth - width - 8))}px`;
    panel.style.top = `${Math.max(4, Math.min(menu.y, innerHeight - height - 8))}px`;
  });

  /** Links in text that can be edited. A plain click there places the cursor. */
  const LINKS = ':is(.nex-doc, [role=application]) :is(a[href], [data-link])';
  function linkTip(link: HTMLElement) {
    const href = link.dataset.link ?? link.getAttribute('href') ?? '';
    return href.startsWith('#') ? 'Ctrl+click to go there' : `Ctrl+click to open ${href}`;
  }

  function hideTip() {
    clearTimeout(tipTimer);
    tip = null;
  }

  function onpointerover(event: PointerEvent) {
    const target = (event.target as Element).closest?.<HTMLElement>(`[data-tip], ${LINKS}`);
    hideTip();
    const text = target?.dataset.tip ?? (target?.matches(LINKS) ? linkTip(target) : '');
    if (!target || !text) return;
    tipTimer = setTimeout(() => {
      if (!target.isConnected) return;
      const r = target.getBoundingClientRect();
      const below = r.bottom + 30 < innerHeight;
      const half = Math.min(160, text.length * 3.4 + 10);
      tip = {
        text,
        x: Math.max(half + 4, Math.min(innerWidth - half - 4, r.left + r.width / 2)),
        y: below ? r.bottom + 6 : r.top - 30,
      };
    }, 450);
  }

  function onpointerdown(event: PointerEvent) {
    hideTip();
    if (feedback.menu && !menuPanel?.contains(event.target as Node)) feedback.menu = null;
  }
</script>

<svelte:window
  {onpointerover}
  onpointerdowncapture={onpointerdown}
  onkeydowncapture={(e) => {
    hideTip();
    if (e.key === 'Escape' && feedback.menu) {
      e.stopPropagation();
      feedback.menu = null;
    }
  }}
  onblur={() => (feedback.menu = null)}
/>

{#if feedback.menu}
  {#key feedback.menu}
    <div bind:this={menuPanel} class="context" popover="manual">
      <MenuList items={feedback.menu.items} onclose={() => (feedback.menu = null)} label="Context menu" />
    </div>
  {/key}
{/if}

{#if tip}
  <div class="tip" role="tooltip" style:left="{tip.x}px" style:top="{tip.y}px">{tip.text}</div>
{/if}

<div class="toasts" role="status" aria-live="polite">
  {#each feedback.toasts as toast (toast.id)}
    {const Icon = $derived(ICONS[toast.tone])}
    <div class="toast {toast.tone}">
      <Icon size={16} />
      <span>{toast.message}</span>
      {#if toast.action}
        {const action = $derived(toast.action)}
        <button
          type="button"
          class="action"
          onclick={() => {
            feedback.dismiss(toast.id);
            action.run();
          }}
        >
          {action.label}
        </button>
      {/if}
      <button type="button" class="dismiss" aria-label="Dismiss" onclick={() => feedback.dismiss(toast.id)}>
        <X size={14} />
      </button>
    </div>
  {/each}
</div>

{#if feedback.question}
  {const question = $derived(feedback.question)}
  <Dialog
    title={question.title}
    onclose={() => question.answer(null)}
    onsubmit={() => question.answer(question.choices[0].id)}
  >
    <p>{question.message}</p>
    {#snippet footer()}
      <Button onclick={() => question.answer(null)}>Cancel</Button>
      {#each question.choices.toReversed() as choice (choice.id)}
        <Button
          tone={choice.tone ?? 'secondary'}
          data-choice={choice.id}
          data-autofocus={choice.tone === 'primary' ? '' : undefined}
          onclick={() => question.answer(choice.id)}
        >
          {choice.label}
        </Button>
      {/each}
    {/snippet}
  </Dialog>
{/if}

<style>
  .context {
    position: fixed;
    inset: auto;
    margin: 0;
    padding: 6px;
    border: 0;
    border-radius: var(--radius-lg);
    background: var(--surface);
    color: var(--text);
    box-shadow: var(--shadow-2);
  }
  .tip {
    position: fixed;
    z-index: 90;
    max-width: 320px;
    padding: 4px 8px;
    border-radius: var(--radius-sm);
    background: var(--text);
    color: var(--surface);
    font-size: var(--text-sm);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    pointer-events: none;
    transform: translateX(-50%);
  }
  .toasts {
    position: fixed;
    right: 16px;
    bottom: 40px;
    z-index: 80;
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: 360px;
    pointer-events: none;
  }
  .toast {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 10px 10px 10px 12px;
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-2);
    pointer-events: auto;
    user-select: text;
  }
  .toast > :global(svg) {
    flex: none;
    margin-top: 1px;
  }
  .toast span {
    flex: 1;
    overflow-wrap: anywhere;
  }
  .info > :global(svg) {
    color: var(--accent);
  }
  .success > :global(svg) {
    color: var(--success);
  }
  .warning > :global(svg) {
    color: var(--warning);
  }
  .error > :global(svg) {
    color: var(--danger);
  }
  .toast button {
    flex: none;
    height: 20px;
    padding: 0 4px;
    border: 0;
    border-radius: 3px;
    background: none;
  }
  .toast button:hover {
    background: var(--hover);
  }
  .action {
    font-weight: 600;
    color: var(--accent);
  }
  .dismiss {
    color: var(--text-3);
  }
</style>
