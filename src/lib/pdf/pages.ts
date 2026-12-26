/** Reads "1-3, 8" into page numbers in the order written, or null if it makes no sense. */
export function parsePages(text: string, count: number): number[] | null {
  const pages: number[] = [];
  for (const piece of text.split(/[,;]/)) {
    const match = /^\s*(\d*)\s*(-?)\s*(\d*)\s*$/.exec(piece);
    if (!match) return null;
    const [, from, dash, to] = match;
    if (!from && !to) return null;
    const first = from ? Number(from) : 1;
    const last = dash ? (to ? Number(to) : count) : first;
    if (first < 1 || last > count || first > last || (!dash && to)) return null;
    for (let page = first; page <= last; page++) if (!pages.includes(page)) pages.push(page);
  }
  return pages;
}

export const turn = (rotation: number, by: number) => (((rotation + by) % 360) + 360) % 360;
