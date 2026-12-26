import { TextSelection } from 'prosemirror-state';
import { expect, test } from 'vitest';
import { openedDoc, writerFile } from '../../test-backend';
import { Tab } from '../app.svelte';
import * as cmd from './commands';
import { flattenLists, WriterEditor } from './editor.svelte';
import { defaultLevels, formatNumber, markers } from './numbering';
import { normaliseLink } from './pages';
import { marginContent, renderPrint } from './print';
import { schema, toHex, toModel } from './schema';
import { findMatches, replaceAll, setQuery } from './search';
import { applyTemplate } from './templates';
import type { WriterFile } from './types';

const p = (text: string, attrs = {}) => ({
  type: 'paragraph',
  attrs,
  ...(text ? { content: [{ type: 'text', text }] } : {}),
});

function open(...content: unknown[]) {
  const file = writerFile(content.length ? content : undefined) as WriterFile;
  return new WriterEditor(new Tab(openedDoc(file)), file);
}
const select = (e: WriterEditor, from: number, to = from) =>
  e.dispatch(e.state.tr.setSelection(TextSelection.create(e.state.doc, from, to)));
const model = (e: WriterEditor) => (e.content().doc as { content: Record<string, never>[] }).content;

test('a loaded document converts back to the same model', () => {
  const doc = {
    type: 'doc',
    content: [
      p('Title', { style: 'Heading1', align: 'center' }),
      {
        type: 'paragraph',
        content: [
          {
            type: 'text',
            text: 'red\tbold',
            marks: [
              { type: 'bold', attrs: { on: true } },
              { type: 'color', attrs: { color: '#ff0000' } },
            ],
          },
          { type: 'image', attrs: { media: 'm1', width: 20, height: 10, alt: 'x' } },
          { type: 'opaque', attrs: { xml: '<w:x/>', label: 'Field', text: 'f' } },
        ],
      },
      { type: 'opaque_block', attrs: { xml: '<w:sdt/>', label: 'Control' } },
    ],
  };
  const editor = open(...doc.content);
  expect(toModel(editor.state.doc)).toEqual({
    type: 'doc',
    content: [doc.content[0], doc.content[1], doc.content[2]],
  });
});

test('bold in a bold style is stored as an explicit off', () => {
  const editor = open(p('Heading', { style: 'Heading1' }));
  select(editor, 1, 8);
  expect(editor.info.bold).toBe(true);
  editor.toggle('bold');
  expect(editor.info.bold).toBe(false);
  expect(model(editor)[0]).toMatchObject({ content: [{ marks: [{ type: 'bold', attrs: { on: false } }] }] });
  editor.toggle('bold');
  expect(editor.state.doc.firstChild?.firstChild?.marks).toHaveLength(0);
});

test('undo and redo cover formatting', () => {
  const editor = open(p('text'));
  select(editor, 1, 5);
  editor.setSize(20);
  expect(editor.info.size).toBe(20);
  editor.undo();
  expect(editor.info.size).toBe(11);
  editor.redo();
  expect(editor.info.size).toBe(20);
});

test('lists toggle, nest, number and restart', () => {
  const editor = open(p('a'), p('b'), p('c'), p('d'));
  select(editor, 1, editor.state.doc.content.size - 1);
  editor.toggleList('ordered');
  expect(markers(editor.state.doc, editor.lists).map((m) => m.text)).toEqual(['1.', '2.', '3.', '4.']);
  select(editor, 4);
  editor.run(cmd.indentList);
  expect(markers(editor.state.doc, editor.lists).map((m) => m.text)).toEqual(['1.', 'a.', '2.', '3.']);
  select(editor, 7);
  editor.restartList();
  expect(markers(editor.state.doc, editor.lists).map((m) => m.text)).toEqual(['1.', 'a.', '1.', '2.']);
  select(editor, 10);
  editor.toggleList('ordered');
  expect(markers(editor.state.doc, editor.lists)).toHaveLength(3);
});

test('removing numbering that comes from a style writes an explicit "none"', () => {
  const file = writerFile([p('a', { list: '5', level: 0, listFromStyle: true })]) as WriterFile;
  file.lists['5'] = defaultLevels('ordered');
  const editor = new WriterEditor(new Tab(openedDoc(file)), file);
  editor.run(cmd.removeList);
  expect(model(editor)[0]).toMatchObject({ attrs: { list: '0' } });
  expect(editor.info.list).toBeNull();
});

test('Enter ends a heading and moves a section break to the second half', () => {
  const editor = open(p('Head', { style: 'Heading1' }), p('ab', { sect: '<w:sectPr/>' }));
  select(editor, 5);
  editor.run(cmd.enter);
  expect(model(editor)[1].attrs).toBeUndefined();
  select(editor, 10);
  editor.run(cmd.enter);
  expect(model(editor).map((n) => (n.attrs as { sect?: string } | undefined)?.sect ?? null)).toEqual([
    null,
    null,
    null,
    '<w:sectPr/>',
  ]);
});

test('inserting a table puts the cursor in the first cell', () => {
  const editor = open(p(''));
  editor.run(cmd.insertTable(2, 3));
  expect(editor.info.inTable).toBe(true);
  editor.dispatch(editor.state.tr.insertText('x'));
  expect(editor.state.doc.firstChild?.firstChild?.firstChild?.textContent).toBe('x');
  expect(editor.state.doc.childCount).toBe(2);
});

test('search finds across formatting and respects its options', () => {
  const editor = open({
    type: 'paragraph',
    content: [
      { type: 'text', text: 'Cat c' },
      { type: 'text', text: 'at', marks: [{ type: 'bold' }] },
      { type: 'text', text: ' cats a.b' },
    ],
  });
  const find = (text: string, matchCase = false, wholeWord = false) =>
    findMatches(editor.state.doc, { text, matchCase, wholeWord }).length;
  expect(find('cat')).toBe(3);
  expect(find('cat', true)).toBe(2);
  expect(find('cat', false, true)).toBe(2);
  expect(find('a.b')).toBe(1);
  expect(find('axb')).toBe(0);
  editor.dispatch(setQuery(editor.state, { text: 'cat', matchCase: false, wholeWord: false }));
  const { tr, count } = replaceAll(editor.state, 'dog');
  editor.dispatch(tr);
  expect(count).toBe(3);
  expect(editor.state.doc.textContent).toBe('dog dog dogs a.b');
});

test('links are added, changed and removed as a whole', () => {
  const editor = open(p('see here now'));
  select(editor, 5, 9);
  editor.setLink('https://a.example', 'here');
  select(editor, 7);
  expect(cmd.linkRange(editor.state)).toEqual({ from: 5, to: 9, href: 'https://a.example' });
  editor.setLink('https://b.example', 'there');
  expect(editor.state.doc.textContent).toBe('see there now');
  select(editor, 7);
  editor.removeLink();
  expect(cmd.linkRange(editor.state)).toBeNull();
  expect(normaliseLink('example.com')).toBe('https://example.com');
  expect(normaliseLink('me@example.com')).toBe('mailto:me@example.com');
  expect(normaliseLink('javascript:alert(1)')).toBeNull();
  expect(normaliseLink('file:///c:/x')).toBeNull();
});

test('contents lists headings, links to them and can be rebuilt', () => {
  const editor = open(p('One', { style: 'Heading1' }), p('body'), p('Two', { style: 'Heading2' }));
  select(editor, 1);
  editor.updateContents();
  const names = () => model(editor).map((n) => (n.attrs as { style?: string })?.style);
  expect(names()).toEqual(['TOC1', 'TOC2', 'Heading1', undefined, 'Heading2']);
  editor.updateContents();
  expect(names()).toEqual(['TOC1', 'TOC2', 'Heading1', undefined, 'Heading2']);
  const xml = JSON.stringify(editor.content().doc);
  expect(xml.match(/bookmarkStart/g)).toHaveLength(2);
  expect(xml.match(/fldCharType=\\"begin/g)).toHaveLength(1);
});

test('nested HTML lists become flat paragraphs', () => {
  const html = flattenLists('<ul><li>a<ol><li>b</li></ol></li><li><p>c</p></li></ul>');
  const box = document.createElement('div');
  box.innerHTML = html;
  const items = [...box.querySelectorAll('p')].map((e) => [e.textContent, e.dataset.level]);
  expect(items).toEqual([
    ['a', '0'],
    ['b', '1'],
    ['c', '0'],
  ]);
});

test('print output has page rules, headers, markers and no editor parts', () => {
  const editor = open(p('item', { list: 'n1' }), p('', {}), {
    type: 'opaque_block',
    attrs: { xml: '', label: 'Chart' },
  });
  editor.lists.n1 = defaultLevels('bullet');
  editor.setHeaderFooter('footer', [{ text: 'Page {page} of {pages} "x"', align: 'center' }]);
  const root = document.createElement('div');
  const size = renderPrint(root, {
    ...editor,
    doc: editor.state.doc,
    page: editor.page,
    header: editor.header,
    footer: editor.footer,
  });
  expect(size).toEqual({ width: 210, height: 297 });
  const css = root.querySelector('style')?.textContent ?? '';
  expect(css).toContain('@page{size:210mm 297mm;margin:25.4mm 25.4mm 25.4mm 25.4mm');
  expect(css).toContain('@bottom-center{content:"Page " counter(page) " of " counter(pages)');
  expect(root.querySelector('p')?.dataset.marker).toBe('•');
  expect(root.querySelector('.opaque-block')?.textContent).toBe('[Chart]');
  expect(marginContent('a"}\\')).toBe('"a\\22 \\7d \\5c "');
});

test('helpers', () => {
  expect(formatNumber(28, 'lowerLetter')).toBe('bb');
  expect(formatNumber(1994, 'upperRoman')).toBe('MCMXCIV');
  expect(toHex('rgb(255, 0, 16)')).toBe('#ff0010');
  expect(toHex('rgba(0, 0, 0, 0)')).toBeNull();
  expect(cmd.countWords(open(p('two words'), p("it's")).state.doc)).toEqual({ words: 3, characters: 13 });
});

test('every template is a valid document', () => {
  for (const id of ['letter', 'report', 'resume', 'minutes']) {
    const file = writerFile() as WriterFile;
    applyTemplate(file, id);
    const editor = new WriterEditor(new Tab(openedDoc(file)), file);
    expect(editor.state.doc.childCount).toBeGreaterThan(5);
  }
  expect(schema.nodes.paragraph).toBeTruthy();
});
