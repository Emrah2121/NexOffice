import { DOMParser, DOMSerializer, Schema, type Mark, type Node as PMNode } from 'prosemirror-model';
import { clean, paragraphCss, PARA_KEYS, pick, runCss } from './text';
import type { Level, Paragraph, ParaProps, Run, TextBody, Theme } from './types';

/** Marks copied text of this run, so that outside pages cannot supply raw document XML. */
const RUN = crypto.randomUUID();

const DOM = {
  p: (node: PMNode) => ['p', { 'data-nex': RUN, 'data-attrs': JSON.stringify(node.attrs) }, 0] as const,
  run: (mark: Mark) =>
    ['span', { 'data-nex': RUN, 'data-attrs': JSON.stringify(mark.attrs.run) }, 0] as const,
};
const read = (el: HTMLElement) => {
  try {
    return JSON.parse(el.dataset.attrs ?? '');
  } catch {
    return false as const;
  }
};

/** The text of one box. How it looks depends on the box, so each edit has a schema of its own. */
export function makeSchema(style: Level[], theme: Theme) {
  return new Schema({
    nodes: {
      doc: { content: 'paragraph+' },
      paragraph: {
        content: 'inline*',
        attrs: {
          level: { default: 0 },
          props: { default: {} },
          xml: { default: null },
          end: { default: null },
        },
        toDOM: (node) => ['p', { style: paragraphCss(toParagraph(node), style, theme) }, 0],
        parseDOM: [{ tag: `p[data-nex="${RUN}"]`, getAttrs: read }],
      },
      text: { group: 'inline' },
      hard_break: {
        inline: true,
        group: 'inline',
        selectable: false,
        toDOM: () => ['br'],
        parseDOM: [{ tag: 'br' }],
      },
      /** Fields and content that cannot be edited here, such as equations. */
      token: {
        inline: true,
        group: 'inline',
        atom: true,
        attrs: { run: {} },
        toDOM: (node) => [
          'span',
          { class: 'token', style: runCss(node.attrs.run, theme) },
          node.attrs.run.text || '…',
        ],
      },
    },
    marks: {
      run: {
        attrs: { run: {} },
        toDOM: ({ attrs: { run } }) => [
          'span',
          { style: runCss(run, theme), ...(run.link ? { 'data-link': run.link } : {}) },
          0,
        ],
        parseDOM: [
          {
            tag: `span[data-nex="${RUN}"]`,
            getAttrs: (el) => {
              const run = read(el);
              return run && { run };
            },
          },
        ],
      },
    },
  });
}
export type TextSchema = ReturnType<typeof makeSchema>;

export const isOwnCopy = (html: string) => html.includes(`data-nex="${RUN}"`);
export const clipboardSerializer = (schema: TextSchema) =>
  new DOMSerializer(
    { ...DOMSerializer.nodesFromSchema(schema), paragraph: DOM.p as never },
    { run: DOM.run as never },
  );
export const clipboardParser = (schema: TextSchema) => DOMParser.fromSchema(schema);

export function fromBody(schema: TextSchema, body: TextBody): PMNode {
  const { doc, paragraph, hard_break, token } = schema.nodes;
  const list = body.paragraphs.length ? body.paragraphs : [{ level: 0, runs: [] } as Paragraph];
  return doc.create(
    null,
    list.map((p) => {
      const content: PMNode[] = [];
      for (const { text, ...run } of p.runs) {
        if (run.field !== undefined || run.kept !== undefined) {
          content.push(token.create({ run: { text, ...run } }));
          continue;
        }
        const marks = Object.keys(run).length ? [schema.marks.run.create({ run })] : [];
        text.split('\n').forEach((part, i) => {
          if (i) content.push(hard_break.create(null, null, marks));
          if (part) content.push(schema.text(part, marks));
        });
      }
      return paragraph.create(
        { level: p.level, props: pick(p as ParaProps, PARA_KEYS), xml: p.xml ?? null, end: p.end ?? null },
        content,
      );
    }),
  );
}

export function toParagraph(node: PMNode): Paragraph {
  const runs: Run[] = [];
  let last: Mark | null | undefined;
  node.forEach((child) => {
    if (child.type.name === 'token') {
      runs.push(child.attrs.run);
      last = undefined;
      return;
    }
    const text = child.isText ? (child.text ?? '') : '\n';
    const mark = child.marks[0] ?? null;
    if (last !== undefined && (last === mark || (last && mark?.eq(last)))) {
      runs[runs.length - 1] = { ...runs[runs.length - 1], text: runs[runs.length - 1].text + text };
    } else {
      runs.push({ text, ...mark?.attrs.run });
    }
    last = mark;
  });
  const { level, props, xml, end } = node.attrs;
  return clean({ level, ...props, runs, xml, end }) as Paragraph;
}

export function toParagraphs(doc: PMNode): Paragraph[] {
  const out: Paragraph[] = [];
  doc.forEach((node) => out.push(toParagraph(node)));
  return out;
}
