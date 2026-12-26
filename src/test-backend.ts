import type { Boot, Opened } from '$lib/types';

/** Stands in for the Rust core. Tests set the commands they need. */
export const backend: Record<string, (args: Record<string, unknown>) => unknown> = {};
export const calls: { command: string; args: Record<string, unknown> }[] = [];

export const callsTo = (command: string) => calls.filter((c) => c.command === command).map((c) => c.args);

export const BOOT: Boot = { version: '1.0.0', settings: {}, recent: [], recovery: [], files: [] };

export function resetBackend() {
  for (const key of Object.keys(backend)) delete backend[key];
  calls.length = 0;
  Object.assign(backend, {
    boot: () => BOOT,
    recent_list: () => [],
    set_setting: () => null,
    doc_close: () => null,
  });
}

export async function invoke(command: string, args: Record<string, unknown> = {}) {
  calls.push({ command, args });
  const handler = backend[command];
  if (!handler) throw { code: 'internal', message: `No handler for ${command}` };
  return handler(args);
}

export const STYLE = {
  id: 'Normal',
  name: 'Normal',
  font: 'Calibri',
  size: 11,
  bold: false,
  italic: false,
  underline: false,
  color: null,
  align: null,
  before: 0,
  after: 8,
  line: 1.08,
  indent: 0,
  indentRight: 0,
  firstLine: 0,
  outline: null,
  contextual: false,
};

export function writerFile(content: unknown[] = [{ type: 'paragraph' }]) {
  const empty = () => ({ paragraphs: [], complex: false, changed: false });
  return {
    doc: { type: 'doc', content },
    page: { width: 210, height: 297, top: 25.4, right: 25.4, bottom: 25.4, left: 25.4 },
    header: empty(),
    footer: empty(),
    styles: [
      STYLE,
      { ...STYLE, id: 'Heading1', name: 'heading 1', bold: true, size: 16, outline: 0 },
      { ...STYLE, id: 'Heading2', name: 'heading 2', bold: true, size: 13, outline: 1 },
    ],
    defaultStyle: 'Normal',
    lists: {},
    sections: 1,
  };
}

let nextId = 0;
export function openedDoc(content: unknown = writerFile(), extra: Partial<Opened> = {}): Opened {
  return {
    id: `d${++nextId}`,
    kind: 'document',
    format: 'docx',
    path: null,
    name: 'Document 1',
    readOnly: false,
    dirty: false,
    warnings: [],
    content,
    ...extra,
  };
}
