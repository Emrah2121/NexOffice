import { cssFont, lineHeight, styleClass } from './schema';
import type { StyleInfo } from './types';

/** Style sheet for a document's paragraph styles, limited to elements inside `scope`. */
export function styleSheet(styles: StyleInfo[], defaultStyle: string, scope: string): string {
  const rules: string[] = [];
  const rule = (selector: string, s: StyleInfo) => {
    const css = [
      `font-family:${s.font ? cssFont(s.font) + ',' : ''}Calibri,"Segoe UI",sans-serif`,
      `font-size:${s.size ?? 10}pt`,
      `font-weight:${s.bold ? 'bold' : 'normal'}`,
      `font-style:${s.italic ? 'italic' : 'normal'}`,
      `text-decoration:${s.underline ? 'underline' : 'none'}`,
      `color:${s.color ?? '#000'}`,
      `text-align:${s.align ?? 'left'}`,
      `margin:${s.before}pt ${s.indentRight}pt ${s.after}pt ${s.indent}pt`,
      `text-indent:${s.firstLine}pt`,
      `line-height:${lineHeight(s.line ?? 1)}`,
    ];
    rules.push(`${selector}{${css.join(';')}}`);
  };
  const base = styles.find((s) => s.id === defaultStyle) ?? styles[0];
  if (base) rule(`${scope} :is(p,h1,h2,h3,h4,h5,h6)`, base);
  for (const style of styles) {
    const selector = `${scope} .${styleClass(style.id)}`;
    rule(selector, style);
    if (style.contextual) {
      rules.push(`${selector}:has(+ .${styleClass(style.id)}){margin-bottom:0}`);
      rules.push(`${selector} + .${styleClass(style.id)}{margin-top:0}`);
    }
  }
  return rules.join('\n');
}
