import type { Component } from 'svelte';

/** Toasts, questions and context menus, shown by one host component each. */

export type ToastTone = 'info' | 'success' | 'warning' | 'error';
export interface Toast {
  id: number;
  tone: ToastTone;
  message: string;
  action?: { label: string; run: () => void };
}

export interface Choice {
  id: string;
  label: string;
  tone?: 'primary' | 'danger';
}
export interface Question {
  title: string;
  message: string;
  choices: Choice[];
  answer: (id: string | null) => void;
}

export interface MenuItem {
  label: string;
  icon?: Component;
  shortcut?: string;
  disabled?: boolean;
  checked?: boolean;
  danger?: boolean;
  run: () => void;
}
export type MenuEntry = MenuItem | 'separator';

let nextToast = 0;

class Feedback {
  toasts = $state<Toast[]>([]);
  question = $state.raw<Question | null>(null);
  menu = $state.raw<{ x: number; y: number; items: MenuEntry[] } | null>(null);

  toast(message: string, tone: ToastTone = 'info', action?: Toast['action']) {
    const id = ++nextToast;
    this.toasts = [...this.toasts.slice(-3), { id, tone, message, action }];
    const time = tone === 'error' || tone === 'warning' ? 9000 : 4000;
    setTimeout(() => this.dismiss(id), time);
  }

  dismiss(id: number) {
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }

  /** Resolves to the chosen id, or null if the user cancelled. */
  ask(title: string, message: string, choices: Choice[]): Promise<string | null> {
    this.question?.answer(null);
    return new Promise((resolve) => {
      this.question = {
        title,
        message,
        choices,
        answer: (id) => {
          this.question = null;
          resolve(id);
        },
      };
    });
  }

  openMenu(event: MouseEvent, items: MenuEntry[]) {
    event.preventDefault();
    this.menu = { x: event.clientX, y: event.clientY, items };
  }
}

export const feedback = new Feedback();
