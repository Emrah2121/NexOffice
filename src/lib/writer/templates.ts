import { defaultLevels } from './numbering';
import type { WriterFile } from './types';

type Model = Record<string, unknown>;
type Attrs = Record<string, unknown>;

const text = (value: string, ...marks: string[]): Model => ({
  type: 'text',
  text: value,
  ...(marks.length ? { marks: marks.map((type) => ({ type })) } : {}),
});
const p = (content: string | Model[] = '', attrs: Attrs = {}): Model => ({
  type: 'paragraph',
  attrs,
  ...(content.length ? { content: typeof content === 'string' ? [text(content)] : content } : {}),
});
const h = (level: number, value: string) => p(value, { style: `Heading${level}` });
const item = (value: string, list = 'n1') => p(value, { list, level: 0 });
const table = (widths: number[], rows: string[][]): Model => ({
  type: 'table',
  content: rows.map((row, r) => ({
    type: 'table_row',
    content: row.map((cell, c) => ({
      type: 'table_cell',
      attrs: { colwidth: [widths[c]], ...(r === 0 ? { background: '#e8eefc' } : {}) },
      content: [p(cell ? [r === 0 ? text(cell, 'bold') : text(cell)] : '', { after: 0 })],
    })),
  })),
});

const TEMPLATES: Record<string, () => Model[]> = {
  letter: () => [
    p([text('[Your name]', 'bold')], { after: 0 }),
    p('[Street address]', { after: 0 }),
    p('[City, postcode]', { after: 24 }),
    p('[Date]', { after: 24 }),
    p('[Recipient name]', { after: 0 }),
    p('[Company]', { after: 0 }),
    p('[Address]', { after: 24 }),
    p('Dear [Name],'),
    p('[Say in one sentence why you are writing.]'),
    p('[Give the details the reader needs to decide or act.]'),
    p('[Say what you would like to happen next, and by when.]'),
    p('Yours sincerely,', { before: 12, after: 36 }),
    p('[Your name]'),
  ],
  report: () => [
    p('[Report title]', { style: 'Title' }),
    p('[Author], [date]', { style: 'Subtitle' }),
    h(1, 'Summary'),
    p('[The main finding and what you recommend, in three sentences or fewer.]'),
    h(1, 'Background'),
    p('[What prompted this report, and what it covers.]'),
    h(1, 'Findings'),
    p('[Introduce the figures below.]'),
    table(
      [220, 190, 190],
      [
        ['Measure', 'Last period', 'This period'],
        ['[Measure]', '', ''],
        ['[Measure]', '', ''],
      ],
    ),
    p('', { after: 0 }),
    h(1, 'Recommendations'),
    item('[First recommendation]', 'n2'),
    item('[Second recommendation]', 'n2'),
  ],
  resume: () => [
    p('[Your name]', { style: 'Title', align: 'center' }),
    p('[Phone] | [Email] | [City]', { align: 'center', after: 12 }),
    h(2, 'Profile'),
    p('[Two sentences: what you do, and what you are looking for.]'),
    h(2, 'Experience'),
    p([text('[Job title], [Company]', 'bold')], { after: 0 }),
    p([text('[Start] to [end]', 'italic')], { after: 4 }),
    item('[A result you achieved, with a number]'),
    item('[A responsibility relevant to the new role]'),
    p([text('[Job title], [Company]', 'bold')], { before: 10, after: 0 }),
    p([text('[Start] to [end]', 'italic')], { after: 4 }),
    item('[A result you achieved]'),
    h(2, 'Education'),
    p('[Qualification], [School], [year]'),
    h(2, 'Skills'),
    p('[Skill], [skill], [skill]'),
  ],
  minutes: () => [
    p('[Meeting name]', { style: 'Title' }),
    p([text('Date: ', 'bold'), text('[date and time]')], { after: 0 }),
    p([text('Present: ', 'bold'), text('[names]')], { after: 0 }),
    p([text('Apologies: ', 'bold'), text('[names]')]),
    h(2, 'Agenda'),
    item('[Topic]', 'n2'),
    item('[Topic]', 'n2'),
    h(2, 'Decisions'),
    item('[What was decided]'),
    h(2, 'Actions'),
    table(
      [330, 150, 120],
      [
        ['Action', 'Owner', 'Due'],
        ['', '', ''],
        ['', '', ''],
      ],
    ),
    p(''),
  ],
};

export function applyTemplate(file: WriterFile, id: string) {
  const make = TEMPLATES[id];
  if (!make) throw new Error(`Unknown template "${id}"`);
  file.lists.n1 = defaultLevels('bullet');
  file.lists.n2 = defaultLevels('ordered');
  file.doc = { type: 'doc', content: make() };
}
