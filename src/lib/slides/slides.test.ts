import { expect, test } from 'vitest';
import { Tab } from '$lib/app.svelte';
import { backend, openedDoc } from '../../test-backend';
import { css } from './color';
import { SlidesEditor } from './editor.svelte';
import { between, bounds, resize, snap } from './geometry';
import { changeLayout, detach } from './layouts';
import { GALLERY, outlines, scalePath } from './shapes';
import { applyTemplate } from './templates';
import { markers, numberText, plainText, renderText } from './text';
import { THEMES } from './themes';
import type { Deck, Level, Obj, Paragraph } from './types';

const theme = { ...THEMES[0], part: 'ppt/theme/theme1.xml' };
const style = (size: number, bullet = false): Level[] =>
  Array.from({ length: 9 }, (_, i) => ({
    para: {
      align: 'left' as const,
      margin: bullet ? 18 + i * 32 : 0,
      indent: bullet ? -18 : 0,
      bullet: bullet ? ({ kind: 'char', text: '•' } as const) : ({ kind: 'none' } as const),
    },
    run: { size, color: 'dk1', font: '+mn-lt', bold: false },
  }));
const body = (text = ''): NonNullable<Obj['text']> => ({
  paragraphs: [{ level: 0, runs: text ? [{ text }] : [] }],
  anchor: 'top',
  insets: [7.2, 3.6, 7.2, 3.6],
  wrap: true,
  fit: 'none',
  scale: 1,
  tighten: 0,
  turn: 0,
});
const object = (id: number, extra: Partial<Obj> = {}): Obj => ({
  id,
  kind: 'shape',
  name: `Box ${id}`,
  x: 0,
  y: 0,
  w: 100,
  h: 50,
  rotation: 0,
  flipH: false,
  flipV: false,
  shape: 'rect',
  style: 0,
  ...extra,
});
const holder = (id: number, kind: string, idx: number, y: number, styleIndex: number): Obj =>
  object(id, {
    placeholder: { kind, idx },
    y,
    w: 800,
    h: 80,
    style: styleIndex,
    text: body(),
    label: `Add ${kind}`,
  });

function deck(): Deck {
  const layout = (name: string, placeholders: Obj[]) => ({
    part: `${name}.xml`,
    name,
    theme: 0,
    background: { kind: 'solid' as const, color: 'lt1' },
    fixed: [],
    placeholders,
  });
  return {
    width: 960,
    height: 540,
    themes: [structuredClone(theme)],
    styles: [style(18), style(40), style(24, true)],
    textStyle: 0,
    layouts: [
      layout('Title', [holder(2, 'ctrTitle', 0, 100, 1), holder(3, 'subTitle', 1, 300, 0)]),
      layout('Content', [holder(2, 'title', 0, 20, 1), holder(3, 'obj', 1, 120, 2)]),
      layout('Section', [holder(2, 'title', 0, 200, 1)]),
      layout('Two', [holder(2, 'title', 0, 20, 1), holder(3, 'obj', 1, 120, 2), holder(4, 'obj', 2, 320, 2)]),
      layout('Heading', [holder(2, 'title', 0, 20, 1)]),
      layout('Blank', []),
    ],
    slides: [],
  };
}

function open(content = deck()) {
  const opened = openedDoc(content, { kind: 'presentation', format: 'pptx' });
  const editor = new SlidesEditor(new Tab(opened), content);
  if (!content.slides.length) editor.start();
  return editor;
}

test('colours follow the theme and its changes', () => {
  expect(css('accent1', theme)).toBe('#257de0');
  expect(css('#336699;alpha=50000', theme)).toBe('rgb(51 102 153 / 50%)');
  const office = { ...theme, colors: { ...theme.colors, accent1: '#4472c4' } };
  // Values that Office shows for these names.
  expect(css('accent1;lumMod=75000', office)).toBe('#2f5597');
  expect(css('accent1;lumMod=40000;lumOff=60000', office)).toBe('#b4c7e7');
  expect(css('missing', theme)).toBe('#000000');
});

test('every shape in the gallery has an outline of its own', () => {
  const box = outlines({ shape: 'rect', w: 100, h: 60 })[0].d;
  for (const [shape] of GALLERY.flatMap((g) => g.shapes)) {
    const name = /arrow$/.test(shape) || shape === 'doubleArrow' ? 'line' : shape;
    const d = outlines({ shape: name, w: 100, h: 60 })
      .map((o) => o.d)
      .join('');
    expect(d, shape).toMatch(/^M/);
    expect(d, shape).not.toMatch(/NaN|Infinity|undefined/);
    if (shape !== 'rect') expect(d, shape).not.toBe(box);
  }
  expect(scalePath('M0 0L10 20A5 5 0 0 1 10 10Z', 2, 3)).toBe('M0 0L20 60A10 15 0 0 1 20 30Z');
});

test('numbers and bullets count like a list', () => {
  expect(numberText('romanUcPeriod', 14)).toBe('XIV.');
  expect(numberText('alphaLcParenR', 27)).toBe('aa)');
  const number = { kind: 'number', style: 'arabicPeriod', start: 1 } as const;
  const p = (level: number, text = 'x'): Paragraph => ({
    level,
    bullet: number,
    runs: text ? [{ text }] : [],
  });
  const list = [p(0), p(1), p(1), p(0, ''), p(0), p(1), { ...p(0), bullet: { kind: 'none' as const } }, p(0)];
  expect(markers(list, style(18), theme).map((m) => m?.text ?? null)).toEqual([
    '1.',
    '1.',
    '2.',
    null,
    '2.',
    '1.',
    null,
    '1.',
  ]);
});

test('text is drawn as text, never as markup', () => {
  const text = {
    ...body(),
    paragraphs: [{ level: 0, runs: [{ text: '<img src=x onerror=alert(1)>', font: 'a";}b' }] }],
  };
  const [p] = renderText(text, style(18), { doc: 'd', theme, styles: [], number: 1 });
  expect(p.querySelector('img')).toBeNull();
  expect(p.textContent).toContain('<img');
});

test('resizing keeps the opposite corner in place, also when turned', () => {
  const o = object(1, { x: 100, y: 100, rotation: 30 });
  const corner = (b: { x: number; y: number; w: number; h: number }) => {
    const t = Math.PI / 6;
    const [dx, dy] = [-b.w / 2, -b.h / 2];
    return [
      b.x + b.w / 2 + dx * Math.cos(t) - dy * Math.sin(t),
      b.y + b.h / 2 + dx * Math.sin(t) + dy * Math.cos(t),
    ];
  };
  const next = resize(o, [1, 1], 40, 25, false);
  expect(next.w).not.toBe(o.w);
  corner(next).forEach((v, i) => expect(v).toBeCloseTo(corner(o)[i], 1));
  const kept = resize(object(1), [1, 1], 100, 0, true);
  expect([kept.w, kept.h]).toEqual([200, 100]);
  const turned = bounds(object(1, { rotation: 90 }));
  expect([turned.x, turned.y].map(Math.round)).toEqual([25, -25]);
  expect(between(50, 40, 10, 60)).toEqual({ x: 10, y: 40, w: 40, h: 20, flipH: true, flipV: false });
  expect(snap({ x: 47, y: 0, w: 10, h: 10 }, [{ x: 0, y: 200, w: 100, h: 10 }], 5).dx).toBe(-2);
});

test('slides are added, moved and deleted, and all of it can be undone', () => {
  const editor = open();
  expect(editor.tab.dirty).toBe(false);
  const first = editor.current;
  editor.addSlide();
  expect(editor.slide?.layout).toBe(1);
  editor.duplicateSlide();
  editor.addSlide(5);
  expect(editor.slides.map((s) => s.layout)).toEqual([0, 1, 1, 5]);
  expect(new Set(editor.slides.map((s) => s.key)).size).toBe(4);
  editor.moveSlide(3, 0);
  expect(editor.index).toBe(0);
  editor.go(1);
  expect(editor.current).toBe(first);
  editor.deleteSlide();
  expect(editor.slides.map((s) => s.layout)).toEqual([5, 1, 1]);
  for (let i = 0; i < 5; i++) editor.undo();
  expect(editor.slides.map((s) => s.key)).toEqual([first]);
  expect(editor.canUndo).toBe(false);
  for (let i = 0; i < 5; i++) editor.redo();
  expect(editor.slides).toHaveLength(3);
  while (editor.slides.length) editor.deleteSlide();
  expect(editor.content().slides).toEqual([]);
});

test('text is typed, formatted in part, and undone in one step after leaving', () => {
  const editor = open();
  editor.startText(2);
  editor.text!.insert('Hello wide world');
  editor.text!.at(1);
  editor.text!.selectAll();
  editor.flip('bold');
  expect(editor.format.bold).toBe(true);
  const text = () => editor.slides[0].objects[0].text!;
  expect(text().paragraphs[0].runs).toEqual([{ text: 'Hello wide world', bold: true }]);
  editor.text!.insert('One\nTwo');
  expect(plainText(text())).toBe('One\nTwo');
  editor.endText();
  editor.undo();
  expect(plainText(text())).toBe('');
  editor.redo();
  expect(plainText(text())).toBe('One\nTwo');
});

test('lists switch between inherited bullets, none and numbers', () => {
  const editor = open();
  editor.addSlide(1);
  editor.select([3]);
  const p = () => editor.object!.text!.paragraphs[0];
  expect(editor.format.list).toBe('bullet');
  editor.toggleList('bullet');
  expect(p()).toMatchObject({ bullet: { kind: 'none' }, margin: 0, indent: 0 });
  editor.toggleList('bullet');
  expect(p()).toEqual({ level: 0, runs: [] });
  editor.toggleList('number');
  expect(p().bullet).toMatchObject({ kind: 'number' });
  expect(editor.format.list).toBe('number');
});

test('a new layout moves filled boxes and drops empty ones', () => {
  const content = deck();
  const editor = open(content);
  editor.addSlide(3);
  editor.update((o) => ({ ...o, text: body(`text ${o.id}`) }), null, [2, 3, 4]);
  const next = changeLayout(editor.slide!, 1, content);
  expect(next.objects.map((o) => [o.placeholder?.kind, plainText(o.text), o.y])).toEqual([
    ['title', 'text 2', 20],
    ['obj', 'text 3', 120],
    // The second content box has no place there, so it stays as an ordinary box.
    [undefined, 'text 4', 320],
  ]);
  expect(next.objects[2].text!.paragraphs[0].runs[0]).toMatchObject({ size: 24 });
  expect(next.objects[2].text!.paragraphs[0].bullet).toMatchObject({ kind: 'char' });
  const back = changeLayout({ ...next, objects: next.objects.slice(0, 1) }, 3, content);
  expect(back.objects.map((o) => o.placeholder?.idx)).toEqual([0, 1, 2]);
  expect(new Set(back.objects.map((o) => o.id)).size).toBe(3);
});

test('objects are ordered, lined up and spaced out', () => {
  const editor = open();
  editor.addSlide(5);
  editor.add([object(2, { x: 0 }), object(3, { x: 130, y: 40 }), object(4, { x: 500, y: 90 })]);
  editor.distribute('x');
  expect(editor.objects.map((o) => o.x)).toEqual([0, 250, 500]);
  editor.align('top');
  expect(editor.objects.map((o) => o.y)).toEqual([0, 0, 0]);
  const ids = () => editor.slide!.objects.map((o) => o.id);
  editor.select([2]);
  editor.order('forward');
  expect(ids()).toEqual([3, 2, 4]);
  editor.order('front');
  expect(ids()).toEqual([3, 4, 2]);
  editor.order('back');
  expect(ids()).toEqual([2, 3, 4]);
  editor.align('center');
  expect(editor.object!.x).toBe(430);
});

test('a drag is one step in the history', () => {
  const editor = open();
  editor.addSlide(5);
  editor.add([object(2)]);
  for (let i = 0; i < 5; i++) editor.move(10, 0, 'drag-1');
  expect(editor.object!.x).toBe(50);
  editor.undo();
  expect(editor.object!.x).toBe(0);
});

test('copies within a presentation keep their origin, and copies to another one do not', async () => {
  backend.copy_image = (args) => ({ media: `new-${args.media as string}`, width: 1, height: 1 });
  const one = open();
  const from = { part: 'ppt/slides/slide1.xml', index: 4 };
  one.addSlide(5);
  one.add([
    object(5, { kind: 'image', media: 'a', from }),
    object(6, { kind: 'opaque', label: 'Table', from }),
    object(7, { text: body('Words'), from }),
  ]);
  const stored: Record<string, string> = {};
  const data = { setData: (type: string, text: string) => (stored[type] = text) } as unknown as DataTransfer;
  expect(one.copy(data)).toBe(true);
  expect(stored['text/plain']).toBe('Words');
  const html = stored['text/html'];
  await one.paste({ html, text: '', image: null });
  expect(one.objects.map((o) => o.from)).toEqual([from, from, from]);
  expect(new Set(one.slide!.objects.map((o) => o.id)).size).toBe(6);
  const two = open();
  await two.paste({ html, text: '', image: null });
  expect(two.objects.map((o) => [o.kind, o.media, o.from])).toEqual([
    ['image', 'new-a', undefined],
    ['shape', undefined, undefined],
  ]);
});

test('detaching keeps the look of inherited text', () => {
  const content = deck();
  const loose = detach(holder(2, 'title', 0, 0, 1), content);
  expect(loose.placeholder).toBeUndefined();
  expect(loose.style).toBe(0);
  expect(loose.text!.paragraphs[0].end).toMatchObject({ size: 40 });
});

test('templates fill known layouts and leave nothing empty', () => {
  for (const id of ['pitch', 'status']) {
    const content = deck();
    applyTemplate(content, id);
    expect(content.slides.length).toBeGreaterThan(4);
    for (const slide of content.slides) {
      expect(new Set(slide.objects.map((o) => o.id)).size).toBe(slide.objects.length);
      for (const o of slide.objects) if (o.placeholder) expect(plainText(o.text)).not.toBe('');
    }
  }
});
