import { newObjects } from './layouts';
import { THEMES } from './themes';
import type { Align, Anchor, Deck, Obj, Paragraph, RunProps, Slide } from './types';

const [TITLE, CONTENT, SECTION, TWO, HEADING] = [0, 1, 2, 3, 4];

const lines = (text: string, run: RunProps = {}, align?: Align): Paragraph[] =>
  text.split('\n').map((line) => ({
    level: line.startsWith('\t') ? 1 : 0,
    ...(align && { align }),
    runs: line ? [{ text: line.trimStart(), ...run }] : [],
  }));

interface Extra {
  shape?: string;
  fill?: string;
  text?: string;
  run?: RunProps;
  align?: Align;
  anchor?: Anchor;
  adjust?: number[];
}
type Place = [x: number, y: number, w: number, h: number];

function box([x, y, w, h]: Place, extra: Extra): Omit<Obj, 'id'> {
  const { shape = 'rect', fill, text = '', run, align = 'left', anchor = 'top', adjust } = extra;
  return {
    kind: 'shape',
    name: text ? 'Text' : 'Shape',
    ...{ x, y, w, h },
    rotation: 0,
    flipH: false,
    flipV: false,
    shape,
    ...(adjust && { adjust }),
    ...(fill && { fill: { kind: 'solid', color: fill } }),
    text: {
      paragraphs: lines(text, run, align),
      anchor,
      insets: fill ? [14, 10, 14, 10] : [0, 0, 0, 0],
      wrap: true,
      fit: 'none',
      scale: 1,
      tighten: 0,
      turn: 0,
    },
    style: 0,
  };
}

/** A card with a coloured edge, a heading and a few words. */
const card = (x: number, w: number, color: string, head: string, body: string): Omit<Obj, 'id'>[] => [
  box([x, 150, w, 250], { fill: 'lt2' }),
  box([x, 150, w, 5], { fill: color }),
  box([x + 20, 176, w - 40, 34], { text: head, run: { size: 20, bold: true } }),
  box([x + 20, 216, w - 40, 170], { text: body, run: { size: 16 } }),
];

const figure = (x: number, color: string, value: string, label: string): Omit<Obj, 'id'>[] => [
  box([x, 180, 264, 80], { text: value, run: { size: 60, bold: true, color }, anchor: 'bottom' }),
  box([x, 266, 264, 70], { text: label, run: { size: 18 } }),
];

/** An empty text leaves that placeholder out. */
type Sketch = [layout: number, texts: string[], extra?: Omit<Obj, 'id'>[]];

const THREE = [48, 344, 640];

const TEMPLATES: Record<string, { theme: string; slides: Sketch[] }> = {
  pitch: {
    theme: 'NexOffice',
    slides: [
      [TITLE, ['[Company name]', '[What you do, in one sentence]']],
      [
        HEADING,
        ['The problem'],
        [
          ...card(
            THREE[0],
            272,
            'accent1',
            '[Who has it]',
            '[Describe the people or companies this affects]',
          ),
          ...card(THREE[1], 272, 'accent2', '[What it costs]', '[Time, money or chances lost today]'),
          ...card(THREE[2], 272, 'accent3', '[Why now]', '[What has changed that makes this the moment]'),
        ],
      ],
      [
        HEADING,
        ['How it works'],
        [0, 1, 2].flatMap((i) => [
          box([48 + i * 288, 170, 300, 90], {
            shape: i ? 'chevron' : 'homePlate',
            adjust: [30000],
            fill: ['accent1', 'accent1;lumMod=75000', 'accent1;lumMod=50000'][i],
            text: ['1. [Step]', '2. [Step]', '3. [Step]'][i],
            run: { size: 22, bold: true, color: 'lt1' },
            align: 'center',
            anchor: 'middle',
          }),
          box([60 + i * 288, 284, 244, 120], { text: '[What happens in this step]', run: { size: 18 } }),
        ]),
      ],
      [
        TWO,
        [
          'Why we win',
          '[First advantage]\n[Second advantage]\n[Third advantage]',
          '[Others do this]\n[But they cannot do that]\n[And this takes them too long]',
        ],
      ],
      [
        HEADING,
        ['The market'],
        [
          ...figure(48, 'accent1', '[0 m]', '[People or companies who could use this]'),
          ...figure(348, 'accent2', '[0 %]', '[Growth each year]'),
          ...figure(648, 'accent6', '[€0 bn]', '[Spent on this problem today]'),
        ],
      ],
      [
        CONTENT,
        [
          'The team',
          '[Name], [role]\n\t[What makes them right for this]\n[Name], [role]\n\t[What makes them right for this]',
        ],
      ],
      [SECTION, ['We are raising [amount]', '[What the money will achieve, and by when]']],
    ],
  },
  status: {
    theme: 'Harbour',
    slides: [
      [TITLE, ['[Project name]', 'Status update, [date]']],
      [
        HEADING,
        ['Where we are'],
        [
          ...card(THREE[0], 272, 'accent3', 'Done', '[Finished since the last update]\n\n[Another result]'),
          ...card(THREE[1], 272, 'accent4', 'In progress', '[What is being worked on]\n\n[Who is on it]'),
          ...card(THREE[2], 272, 'accent1', 'Next', '[What starts next]\n\n[When it should be done]'),
        ],
      ],
      [
        HEADING,
        ['Timeline'],
        [
          box([48, 264, 864, 6], { fill: 'lt2;lumMod=90000' }),
          ...[0, 1, 2, 3].flatMap((i) => [
            box([48 + i * 224, 256, 22, 22], {
              shape: 'ellipse',
              fill: ['accent3', 'accent3', 'accent4', 'dk2'][i],
            }),
            box([48 + i * 224, 210, 192, 34], { text: '[Date]', run: { size: 18, bold: true } }),
            box([48 + i * 224, 292, 192, 80], { text: '[Milestone]', run: { size: 16 } }),
          ]),
        ],
      ],
      [CONTENT, ['Risks', '[Risk]\n\t[What we are doing about it]\n[Risk]\n\t[What we are doing about it]']],
      [CONTENT, ['Decisions we need', '[Decision], by [date]\n[Decision], by [date]']],
    ],
  },
};

export function applyTemplate(deck: Deck, id: string) {
  const template = TEMPLATES[id];
  if (!template) return;
  const theme = THEMES.find((t) => t.name === template.theme);
  if (theme) deck.themes[0] = { ...structuredClone(theme), part: deck.themes[0].part };
  deck.slides = template.slides.map(([layout, texts, extra = []], i): Slide => {
    const objects = newObjects(deck.layouts[layout]);
    objects.forEach((o, n) => {
      if (o.text && texts[n]) o.text = { ...o.text, paragraphs: lines(texts[n]) };
    });
    let next = objects.length + 2;
    for (const o of extra) objects.push({ ...structuredClone(o), id: next++ });
    return { key: `t${i}`, layout, hidden: false, fixed: true, objects };
  });
}
