import { asError, ipc } from './ipc';
import { feedback } from './feedback.svelte';

export type ThemeChoice = 'light' | 'dark' | 'system';

const DEFAULTS = {
  theme: 'system' as ThemeChoice,
  recoverySeconds: 30,
  spellcheck: true,
  sidebarCollapsed: false,
};
type Values = typeof DEFAULTS;

const systemDark = () => window.matchMedia?.('(prefers-color-scheme: dark)');

class Settings {
  values = $state<Values>({ ...DEFAULTS });
  #systemDark = $state(false);

  get dark() {
    return this.values.theme === 'dark' || (this.values.theme === 'system' && this.#systemDark);
  }

  load(stored: Record<string, unknown>) {
    for (const key of Object.keys(DEFAULTS) as (keyof Values)[]) {
      const value = stored[key];
      if (typeof value === typeof DEFAULTS[key]) (this.values as Record<string, unknown>)[key] = value;
    }
    const query = systemDark();
    this.#systemDark = query?.matches ?? false;
    query?.addEventListener('change', (e) => {
      this.#systemDark = e.matches;
      this.applyTheme();
    });
    this.applyTheme();
  }

  set<K extends keyof Values>(key: K, value: Values[K]) {
    this.values[key] = value;
    if (key === 'theme') this.applyTheme();
    ipc.setSetting(key, value).catch((e) => feedback.toast(asError(e).message, 'error'));
  }

  applyTheme() {
    document.documentElement.dataset.theme = this.dark ? 'dark' : 'light';
  }
}

export const settings = new Settings();
