import { parseArea } from './address';
import type { Area, Edit, StylePatch } from './types';

const DARK = '#14532d';
const LIGHT = '#e7f4ec';
const LINE = { style: 'thin', color: '#c9d3cd' } as const;

/** Rows of texts from a cell on. Empty texts are skipped. */
function rows(start: string, lines: string[][]): Edit {
  const area = parseArea(start) as Area;
  const cells = lines.flatMap((line, r) =>
    line.flatMap((text, c) => (text ? [{ row: area.r1 + r, col: area.c1 + c, text }] : [])),
  );
  return { do: 'input', sheet: 0, cells };
}
const format = (ranges: string, patch: StylePatch): Edit => ({
  do: 'format',
  sheet: 0,
  areas: ranges.split(' ').map((r) => parseArea(r) as Area),
  patch,
});
const widths = (...sizes: number[]): Edit[] =>
  sizes.map((size, i) => ({ do: 'resize', sheet: 0, rows: false, first: i, last: i, size }));
const title = (range: string): Edit[] => [format(range, { size: 20, bold: true, color: DARK })];
const head = (range: string): Edit =>
  format(range, { bold: true, color: '#ffffff', fill: DARK, valign: 'center' });
const grid = (range: string): Edit => format(range, { borders: { which: 'all', line: LINE } });

const isoDay = (offset: number) => {
  const d = new Date();
  d.setDate(d.getDate() + offset);
  const two = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
};

const TEMPLATES: Record<string, () => Edit[]> = {
  budget: () => {
    const costs = [
      ['Rent', '900', '900'],
      ['Food', '350', '372'],
      ['Transport', '80', '64'],
      ['Utilities', '140', '151'],
      ['Phone and internet', '45', '45'],
      ['Health', '60', '20'],
      ['Leisure', '120', '143'],
      ['Savings', '300', '300'],
    ];
    return [
      { do: 'renameSheet', sheet: 0, name: 'Budget' },
      ...widths(26, 14, 14, 14),
      rows('A1', [['Monthly budget']]),
      ...title('A1'),
      rows('A3', [
        ['Income', 'Planned', 'Actual', 'Difference'],
        ['Salary', '2200', '2200', '=C4-B4'],
        ['Other', '150', '120', '=C5-B5'],
        ['Total income', '=SUM(B4:B5)', '=SUM(C4:C5)', '=C6-B6'],
      ]),
      rows('A8', [
        ['Costs', 'Planned', 'Actual', 'Difference'],
        ...costs.map(([name, plan, real], i) => [name, plan, real, `=B${9 + i}-C${9 + i}`]),
        ['Total costs', '=SUM(B9:B16)', '=SUM(C9:C16)', '=B17-C17'],
      ]),
      rows('A19', [['Left over', '=B6-B17', '=C6-C17', '=C19-B19']]),
      head('A3:D3'),
      head('A8:D8'),
      format('B3:D3 B8:D8', { align: 'right' }),
      format('B4:D6 B9:D17 B19:D19', { format: '#,##0.00;[Red]-#,##0.00' }),
      grid('A4:D6'),
      grid('A9:D17'),
      format('A6:D6 A17:D17 A19:D19', { bold: true, fill: LIGHT }),
      {
        do: 'addChart',
        sheet: 0,
        chart: {
          kind: 'bar',
          stacked: false,
          title: 'Planned and actual costs',
          legend: true,
          series: [
            {
              nameRef: 'Budget!$B$8',
              name: '',
              categories: 'Budget!$A$9:$A$16',
              values: 'Budget!$B$9:$B$16',
              color: '#00b894',
            },
            {
              nameRef: 'Budget!$C$8',
              name: '',
              categories: 'Budget!$A$9:$A$16',
              values: 'Budget!$C$9:$C$16',
              color: '#257de0',
            },
          ],
        },
        from: { row: 2, col: 5, dx: 0, dy: 0 },
        to: { row: 19, col: 13, dx: 0, dy: 0 },
      },
      {
        do: 'pageSetup',
        sheet: 0,
        page: { landscape: true, paper: 9, fitWidth: true, gridLines: false, headings: false },
      },
    ];
  },
  invoice: () => [
    { do: 'renameSheet', sheet: 0, name: 'Invoice' },
    ...widths(40, 10, 13, 14),
    rows('A1', [
      ['Invoice', '', 'Number', '1001'],
      ['[Your company]', '', 'Date', isoDay(0)],
      ['[Address]', '', 'Due', '=D2+14'],
      ['[Email or phone]'],
    ]),
    ...title('A1'),
    rows('A6', [['Bill to'], ['[Customer name]'], ['[Customer address]']]),
    rows('A10', [
      ['Description', 'Quantity', 'Price', 'Amount'],
      ['[Product or service]', '2', '50', '=B11*C11'],
      ['[Product or service]', '1', '120', '=B12*C12'],
      ...Array.from({ length: 6 }, (_, i) => ['', '', '', `=IF(B${13 + i}="","",B${13 + i}*C${13 + i})`]),
    ]),
    rows('C20', [
      ['Subtotal', '=SUM(D11:D18)'],
      ['Tax rate', '18%'],
      ['Tax', '=ROUND(D20*D21,2)'],
      ['Total', '=D20+D22'],
    ]),
    rows('A25', [['Please pay by the due date. Thank you.']]),
    head('A10:D10'),
    format('B10:D10', { align: 'right' }),
    grid('A11:D18'),
    format('C11:D18 D20 D22:D23', { format: '#,##0.00' }),
    format('D2:D3', { format: 'yyyy-mm-dd' }),
    format('A6 C1:C3 C20:C23', { bold: true }),
    format('C23:D23', {
      bold: true,
      fill: LIGHT,
      size: 12,
      borders: { which: 'top', line: { style: 'medium', color: DARK } },
    }),
    format('A25', { italic: true, color: '#595f6b' }),
    {
      do: 'pageSetup',
      sheet: 0,
      page: { landscape: false, paper: 9, fitWidth: true, gridLines: false, headings: false },
    },
  ],
  schedule: () => {
    const tasks: [string, string, number, number, string][] = [
      ['Agree on goals', 'Alex', 0, 3, '100%'],
      ['Collect requirements', 'Sam', 3, 5, '100%'],
      ['Design', 'Kim', 8, 7, '60%'],
      ['Build first version', 'Alex', 15, 12, '20%'],
      ['Test', 'Sam', 27, 6, '0%'],
      ['Write guide', 'Kim', 27, 5, '0%'],
      ['Launch', 'Alex', 33, 1, '0%'],
    ];
    return [
      { do: 'renameSheet', sheet: 0, name: 'Schedule' },
      ...widths(28, 13, 12, 9, 12, 10, 13),
      rows('A1', [['Project schedule']]),
      ...title('A1'),
      rows('A3', [
        ['Task', 'Owner', 'Start', 'Days', 'End', 'Done', 'Status'],
        ...tasks.map(([name, owner, start, days, done], i) => {
          const r = 4 + i;
          return [
            name,
            owner,
            isoDay(start),
            String(days),
            `=C${r}+D${r}-1`,
            done,
            `=IF(F${r}=1,"Finished",IF(E${r}<TODAY(),"Late",IF(C${r}<=TODAY(),"In progress","Planned")))`,
          ];
        }),
        ['Total', '', '=MIN(C4:C10)', '=SUM(D4:D10)', '=MAX(E4:E10)', '=SUMPRODUCT(D4:D10,F4:F10)/D11'],
      ]),
      head('A3:G3'),
      grid('A4:G11'),
      format('C4:C11 E4:E11', { format: 'd mmm yyyy' }),
      format('C3:F3', { align: 'right' }),
      format('F4:F11', { format: '0%' }),
      format('A11:G11', { bold: true, fill: LIGHT }),
      { do: 'setFilter', sheet: 0, area: parseArea('A3:G10') },
      { do: 'freeze', sheet: 0, rows: 3, cols: 0 },
      {
        do: 'pageSetup',
        sheet: 0,
        page: { landscape: true, paper: 9, fitWidth: true, gridLines: false, headings: false },
      },
    ];
  },
};

export const templateEdits = (id: string): Edit[] => TEMPLATES[id]?.() ?? [];
