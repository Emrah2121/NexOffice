export interface Area {
  r1: number;
  c1: number;
  r2: number;
  c2: number;
}

export type Span = [first: number, last: number, size: number | null, hidden: boolean];

/** A place inside a cell. Offsets are in EMU. */
export interface Corner {
  row: number;
  col: number;
  dx: number;
  dy: number;
}

export type ChartKind = 'column' | 'bar' | 'line' | 'area' | 'pie' | 'scatter';

export interface Series {
  nameRef: string | null;
  name: string;
  categories: string | null;
  values: string;
  color: string | null;
}

export interface Chart {
  kind: ChartKind;
  stacked: boolean;
  title: string | null;
  legend: boolean;
  series: Series[];
}

export interface SeriesData {
  name: string;
  categories: string[];
  x: (number | null)[];
  values: (number | null)[];
}

export interface SheetObject {
  id: number;
  from: Corner;
  to: Corner;
  chart: Chart | null;
  image: string | null;
  label: string | null;
  imported: boolean;
}

export interface PageSetup {
  landscape: boolean;
  paper: number;
  fitWidth: boolean;
  gridLines: boolean;
  headings: boolean;
}

export interface SheetInfo {
  name: string;
  hidden: boolean;
  foreign: boolean;
  /** Rows and columns in use. */
  used: [number, number];
  defaultWidth: number;
  defaultHeight: number;
  cols: Span[];
  rows: Span[];
  merges: Area[];
  /** Frozen rows and columns. */
  freeze: [number, number];
  filter: { area: Area; active: number[] } | null;
  gridLines: boolean;
  page: PageSetup;
  objects: SheetObject[];
}

export interface BookInfo {
  sheets: SheetInfo[];
  active: number;
  canUndo: string | null;
  canRedo: string | null;
}

export interface CellView {
  r: number;
  c: number;
  t: string;
  s: number;
  /** Alignment when the style does not set one. */
  a: 'l' | 'r' | 'c';
  k?: string;
}

export interface Border {
  style: 'thin' | 'medium' | 'thick' | 'dashed' | 'dotted' | 'double' | 'hair';
  color: string;
}

export interface CellStyle {
  font: string;
  size: number;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  strike: boolean;
  color: string | null;
  fill: string | null;
  align: 'left' | 'center' | 'right' | 'justify' | 'fill' | null;
  valign: 'top' | 'center' | 'bottom';
  wrap: boolean;
  indent: number;
  /** Top, right, bottom, left. */
  borders: (Border | null)[];
  format: string;
}

export interface BorderPatch {
  which: 'all' | 'outer' | 'none' | 'top' | 'bottom' | 'left' | 'right';
  line: Border;
}

export type StylePatch = Partial<Omit<CellStyle, 'borders'>> & { borders?: BorderPatch };

export interface CellWindow {
  cells: CellView[];
  colStyles: [first: number, last: number, style: number][];
  rowStyles: [row: number, style: number][];
  styles: CellStyle[];
  stylesFrom: number;
}

export interface Stats {
  filled: number;
  numbers: number;
  sum: number;
  min: number;
  max: number;
}

export interface Detail {
  input: string;
  style: CellStyle;
  /** The formula cannot be calculated here; its last value is shown. */
  kept: boolean;
}

export interface Applied {
  layout: boolean;
  circular: boolean;
  select: Area | null;
  count: number | null;
}

export interface Change {
  applied: Applied | null;
  info: BookInfo | null;
  canUndo: string | null;
  canRedo: string | null;
}

export interface SortKey {
  col: number;
  descending: boolean;
}

export type Edit =
  | { do: 'input'; sheet: number; cells: { row: number; col: number; text: string }[] }
  | { do: 'clear'; sheet: number; areas: Area[]; what: 'all' | 'contents' | 'formats' }
  | { do: 'format'; sheet: number; areas: Area[]; patch: StylePatch }
  | {
      do: 'paste';
      sheet: number;
      row: number;
      col: number;
      fromSheet: number;
      from: Area;
      mode: 'all' | 'values' | 'formats' | 'formulas';
      cut: boolean;
      into?: Area;
    }
  | { do: 'pasteText'; sheet: number; row: number; col: number; text: string }
  | { do: 'fill'; sheet: number; from: Area; to: Area }
  | { do: 'insert' | 'delete'; sheet: number; rows: boolean; at: number; count: number }
  | { do: 'resize'; sheet: number; rows: boolean; first: number; last: number; size: number | null }
  | { do: 'hide'; sheet: number; rows: boolean; first: number; last: number; hidden: boolean }
  | { do: 'merge' | 'unmerge'; sheet: number; area: Area }
  | { do: 'sort'; sheet: number; area: Area; keys: SortKey[]; header: boolean }
  | { do: 'setFilter'; sheet: number; area: Area | null }
  | { do: 'filterColumn'; sheet: number; col: number; visible: string[] | null }
  | { do: 'freeze'; sheet: number; rows: number; cols: number }
  | { do: 'gridLines'; sheet: number; visible: boolean }
  | { do: 'pageSetup'; sheet: number; page: PageSetup }
  | { do: 'addSheet'; name?: string }
  | { do: 'deleteSheet' | 'duplicateSheet'; sheet: number }
  | { do: 'renameSheet'; sheet: number; name: string }
  | { do: 'moveSheet'; sheet: number; to: number }
  | { do: 'showSheet'; sheet: number; visible: boolean }
  | { do: 'addChart'; sheet: number; chart: Chart; from: Corner; to: Corner }
  | { do: 'changeChart'; sheet: number; id: number; chart: Chart }
  | { do: 'moveObject'; sheet: number; id: number; from: Corner; to: Corner }
  | { do: 'deleteObject'; sheet: number; id: number }
  | { do: 'replace'; sheet: number; find: string; with: string; matchCase: boolean; whole: boolean };
