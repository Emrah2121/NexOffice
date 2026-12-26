/** Mirrors `crates/nex-slides/src/model.rs`. Lengths are points. */

export interface Deck {
  width: number;
  height: number;
  themes: Theme[];
  styles: Level[][];
  textStyle: number;
  layouts: Layout[];
  slides: Slide[];
}

export interface Theme {
  part: string;
  name: string;
  colors: Record<string, string>;
  major: string;
  minor: string;
}

export interface Level {
  para: ParaProps;
  run: RunProps;
}

export interface Layout {
  part: string;
  name: string;
  theme: number;
  background: Fill;
  fixed: Obj[];
  placeholders: Obj[];
}

export interface Slide {
  key: string;
  part?: string;
  layout: number;
  background?: Fill;
  hidden: boolean;
  fixed: boolean;
  objects: Obj[];
}

export interface Placeholder {
  kind: string;
  idx: number;
}

export interface Obj {
  id: number;
  kind: 'shape' | 'image' | 'opaque';
  name: string;
  from?: { part: string; index: number };
  placeholder?: Placeholder;
  x: number;
  y: number;
  w: number;
  h: number;
  rotation: number;
  flipH: boolean;
  flipV: boolean;
  shape: string;
  adjust?: number[];
  path?: { w: number; h: number; d: string };
  fill?: Fill;
  line?: Line;
  text?: TextBody;
  style: number;
  media?: string;
  crop?: [left: number, top: number, right: number, bottom: number];
  alt?: string;
  label?: string;
  children?: Obj[];
  inner?: [number, number];
  fixedSize?: boolean;
}

export type Fill =
  | { kind: 'none' }
  | { kind: 'solid'; color: string }
  | { kind: 'gradient'; stops: [at: number, color: string][]; angle: number; radial?: boolean }
  | { kind: 'image'; media: string };

export interface Line {
  color: string;
  width: number;
  dash: string;
  head?: boolean;
  tail?: boolean;
}

export type Anchor = 'top' | 'middle' | 'bottom';
export type Align = 'left' | 'center' | 'right' | 'justify';

export interface TextBody {
  paragraphs: Paragraph[];
  anchor: Anchor;
  insets: [left: number, top: number, right: number, bottom: number];
  wrap: boolean;
  fit: 'none' | 'shrink' | 'grow';
  scale: number;
  tighten: number;
  turn: number;
}

export type Spacing = { lines: number } | { points: number };
export type Bullet =
  { kind: 'none' } | { kind: 'char'; text: string } | { kind: 'number'; style: string; start: number };

export interface ParaProps {
  align?: Align;
  margin?: number;
  indent?: number;
  line?: Spacing;
  before?: Spacing;
  after?: Spacing;
  bullet?: Bullet;
  bulletColor?: string;
  bulletFont?: string;
  bulletSize?: number;
}

export interface Paragraph extends ParaProps {
  level: number;
  runs: Run[];
  xml?: string;
  end?: Run;
}

export interface RunProps {
  size?: number;
  bold?: boolean;
  italic?: boolean;
  underline?: boolean;
  strike?: boolean;
  caps?: boolean;
  color?: string;
  font?: string;
  shift?: number;
  /** Extra space between letters in points. */
  tracking?: number;
}

export interface Run extends RunProps {
  text: string;
  link?: string;
  field?: string;
  xml?: string;
  kept?: string;
}

/** What drawing an object needs to know about its surroundings. */
export interface Look {
  /** The open document, for its pictures. */
  doc: string;
  theme: Theme;
  styles: Level[][];
  /** Slide number, for fields. */
  number: number;
}
