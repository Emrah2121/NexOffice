import type { Deck, Layout, Obj, Placeholder, Slide, TextBody } from './types';
import { bake, hasText } from './text';

/** Titles match titles, and everything else matches content, as in the file reader. */
const role = (kind: string) =>
  kind === 'title' || kind === 'ctrTitle' ? 'title' : ['dt', 'ftr', 'sldNum'].includes(kind) ? kind : 'body';

export const samePlace = (a?: Placeholder, b?: Placeholder) => a?.kind === b?.kind && a?.idx === b?.idx;

export function newObjects(layout: Layout): Obj[] {
  return layout.placeholders.map((p, i) => {
    const object = structuredClone(p);
    delete object.label;
    delete object.from;
    return { ...object, id: i + 2 };
  });
}

/** The invitation an empty placeholder shows, such as "Click to add a title". */
export const promptOf = (layout: Layout, object: Obj): string | undefined =>
  object.placeholder && !hasText(object.text)
    ? (layout.placeholders.find((p) => samePlace(p.placeholder, object.placeholder))?.label ??
      'Click to add text')
    : undefined;

/** Cuts an object loose from its layout and its original. It keeps its looks. */
export function detach(object: Obj, deck: Deck, foreign = false): Obj {
  const out = structuredClone(object);
  delete out.from;
  delete out.placeholder;
  if (out.text) {
    out.text = bake(out.text, deck.styles[out.style] ?? [], deck.styles[deck.textStyle] ?? [], foreign);
  }
  out.style = deck.textStyle;
  return out;
}

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** Gives a slide another layout: placeholders move to their new places, the rest stays. */
export function changeLayout(slide: Slide, index: number, deck: Deck): Slide {
  const before = deck.layouts[slide.layout];
  const after = deck.layouts[index];
  const free = [...after.placeholders];
  const take = (object: Obj) => {
    const want = object.placeholder!;
    let at = free.findIndex((p) => samePlace(p.placeholder, want));
    if (at < 0) at = free.findIndex((p) => role(p.placeholder!.kind) === role(want.kind));
    return at < 0 ? undefined : free.splice(at, 1)[0];
  };
  const objects: Obj[] = [];
  for (const object of slide.objects) {
    if (!object.placeholder || ['dt', 'ftr', 'sldNum'].includes(object.placeholder.kind)) {
      objects.push(object);
      continue;
    }
    const target = take(object);
    const filled = object.kind !== 'shape' || hasText(object.text);
    if (!target) {
      if (filled) objects.push(object.kind === 'shape' ? detach(object, deck) : object);
      continue;
    }
    const old = before.placeholders.find((p) => samePlace(p.placeholder, object.placeholder));
    const next: Obj = {
      ...object,
      placeholder: target.placeholder,
      x: target.x,
      y: target.y,
      w: target.w,
      h: target.h,
      rotation: target.rotation,
      style: target.style,
    };
    if (object.text && target.text) {
      const { paragraphs, ...now } = object.text;
      const { paragraphs: _, ...was } = old?.text ?? object.text;
      // Settings that came from the old layout are replaced. The user's own stay.
      const settings = { ...now } as Record<string, unknown>;
      for (const key of Object.keys(now)) {
        if (same(now[key as keyof typeof now], was[key as keyof typeof was])) {
          settings[key] = target.text[key as keyof TextBody];
        }
      }
      next.text = { ...(settings as unknown as TextBody), paragraphs };
      void _;
    }
    for (const key of ['fill', 'line'] as const) {
      if (same(object[key], old?.[key])) Object.assign(next, { [key]: target[key] });
    }
    objects.push(next);
  }
  let id = Math.max(1, ...objects.map((o) => o.id));
  for (const rest of free) {
    const [object] = newObjects({ ...after, placeholders: [rest] });
    objects.push({ ...object, id: ++id });
  }
  return { ...slide, layout: index, objects };
}
