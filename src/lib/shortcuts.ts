/** Turns a key event into text such as "Ctrl+Shift+S". */
export function comboOf(event: KeyboardEvent): string {
  const parts: string[] = [];
  if (event.ctrlKey) parts.push('Ctrl');
  if (event.altKey) parts.push('Alt');
  if (event.shiftKey) parts.push('Shift');
  // Letters and digits come from the physical key, so shortcuts work on non-Latin layouts.
  const physical = /^(?:Key([A-Z])|Digit(\d))$/.exec(event.code);
  const letter = physical && (event.ctrlKey || event.altKey) ? (physical[1] ?? physical[2]) : undefined;
  parts.push(letter ?? (event.key.length === 1 ? event.key.toUpperCase() : event.key));
  return parts.join('+');
}

export interface Command {
  id: string;
  title: string;
  group: string;
  shortcut?: string;
  /** Missing means always available. */
  enabled?: () => boolean;
  run: () => void;
}

export function findCommand(commands: Command[], combo: string): Command | undefined {
  return commands.find((c) => c.shortcut === combo && (c.enabled?.() ?? true));
}

/** Ranks by where the words appear; every word must match. */
export function score(text: string, query: string): number {
  const haystack = text.toLocaleLowerCase();
  const words = query.toLocaleLowerCase().split(/\s+/).filter(Boolean);
  let total = 0;
  for (const word of words) {
    const at = haystack.indexOf(word);
    if (at < 0) return 0;
    const startsWord = at === 0 || /[^\p{L}\p{N}]/u.test(haystack[at - 1]);
    total += at === 0 ? 4 : startsWord ? 3 : 1;
  }
  return total;
}
