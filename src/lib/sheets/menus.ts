import type { MenuEntry } from '$lib/feedback.svelte';
import { isCell } from './address';
import { clipboard, type SheetEditor } from './editor.svelte';

export const pasteMenu = (editor: SheetEditor): MenuEntry[] => {
  // Outside text has no formulas or formats to choose from.
  const own = clipboard.clip?.doc === editor.tab.id && !clipboard.clip.cut;
  return [
    { label: 'Paste', shortcut: 'Ctrl+V', run: () => void editor.paste(null) },
    { label: 'Paste values only', disabled: !own, run: () => void editor.paste(null, 'values') },
    { label: 'Paste formulas only', disabled: !own, run: () => void editor.paste(null, 'formulas') },
    { label: 'Paste formatting only', disabled: !own, run: () => void editor.paste(null, 'formats') },
  ];
};

export function cellMenu(editor: SheetEditor): MenuEntry[] {
  const { sheet, area, index } = editor;
  const merged = sheet.merges.some((m) => m.r1 === area.r1 && m.c1 === area.c1);
  return [
    { label: 'Cut', shortcut: 'Ctrl+X', run: () => void editor.copy(true) },
    { label: 'Copy', shortcut: 'Ctrl+C', run: () => void editor.copy() },
    ...pasteMenu(editor),
    'separator',
    { label: 'Insert rows', run: () => editor.insert(true) },
    { label: 'Insert columns', run: () => editor.insert(false) },
    { label: 'Delete rows', run: () => editor.remove(true) },
    { label: 'Delete columns', run: () => editor.remove(false) },
    { label: 'Clear contents', shortcut: 'Del', run: () => editor.clear('contents') },
    'separator',
    { label: 'Sort smallest first', run: () => void editor.sort(false) },
    { label: 'Sort largest first', run: () => void editor.sort(true) },
    'separator',
    {
      label: merged ? 'Unmerge cells' : 'Merge cells',
      disabled: !merged && isCell(area),
      run: () => void editor.apply({ do: merged ? 'unmerge' : 'merge', sheet: index, area }),
    },
    { label: 'Number format…', shortcut: 'Ctrl+1', run: () => (editor.dialog = 'format') },
  ];
}

export function headerMenu(editor: SheetEditor, rows: boolean): MenuEntry[] {
  const [, count] = editor.lines(rows);
  const word = rows ? (count === 1 ? 'row' : 'rows') : count === 1 ? 'column' : 'columns';
  return [
    { label: 'Cut', shortcut: 'Ctrl+X', run: () => void editor.copy(true) },
    { label: 'Copy', shortcut: 'Ctrl+C', run: () => void editor.copy() },
    { label: 'Paste', shortcut: 'Ctrl+V', run: () => void editor.paste(null) },
    'separator',
    { label: `Insert ${count} ${word}`, run: () => editor.insert(rows) },
    { label: `Delete ${count} ${word}`, danger: true, run: () => editor.remove(rows) },
    { label: 'Clear contents', shortcut: 'Del', run: () => editor.clear('contents') },
    'separator',
    { label: rows ? 'Row height…' : 'Column width…', run: () => (editor.dialog = rows ? 'height' : 'width') },
    { label: `Hide ${word}`, run: () => editor.hide(rows, true) },
    { label: `Show hidden ${rows ? 'rows' : 'columns'}`, run: () => editor.hide(rows, false) },
  ];
}

const NUMBERS: [string, string][] = [
  ['General', 'General'],
  ['Number', '#,##0.00'],
  ['Whole number', '#,##0'],
  ['Dollar', '$#,##0.00'],
  ['Euro', '€#,##0.00'],
  ['Pound', '£#,##0.00'],
  ['Manat', '#,##0.00 "₼"'],
  ['Lira', '"₺"#,##0.00'],
  ['Percent', '0%'],
  ['Percent with decimals', '0.00%'],
  ['Scientific', '0.00E+00'],
  ['Date', 'yyyy-mm-dd'],
  ['Short date', 'dd/mm/yyyy'],
  ['Long date', 'd mmmm yyyy'],
  ['Time', 'h:mm'],
  ['Date and time', 'yyyy-mm-dd h:mm'],
  ['Text', '@'],
];
export const FORMATS = NUMBERS.map(([label, value]) => ({ label, value }));
