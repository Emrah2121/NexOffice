import type { Node as PMNode } from 'prosemirror-model';

export interface PageSetup {
  width: number;
  height: number;
  top: number;
  right: number;
  bottom: number;
  left: number;
}
export interface HfParagraph {
  text: string;
  align: string | null;
}
export interface HeaderFooter {
  paragraphs: HfParagraph[];
  complex: boolean;
  changed: boolean;
}
export interface StyleInfo {
  id: string;
  name: string;
  font: string | null;
  size: number | null;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  color: string | null;
  align: string | null;
  before: number;
  after: number;
  line: number | null;
  indent: number;
  indentRight: number;
  firstLine: number;
  outline: number | null;
  contextual: boolean;
}
export interface ListLevel {
  format: string;
  text: string;
  start: number;
  indent: number;
  hanging: number;
}
export type Lists = Record<string, ListLevel[]>;

export interface WriterFile {
  doc: unknown;
  page: PageSetup;
  header: HeaderFooter;
  footer: HeaderFooter;
  styles: StyleInfo[];
  defaultStyle: string;
  lists: Lists;
  sections: number;
}

export type Doc = PMNode;
