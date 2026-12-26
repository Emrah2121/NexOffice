import type { Span } from './types';

/** Positions of rows or columns, in unzoomed pixels. Only sizes that differ are stored. */
export class Axis {
  readonly count: number;
  readonly base: number;
  readonly total: number;
  #first: number[] = [];
  #last: number[] = [];
  #size: number[] = [];
  /** Where each span starts. */
  #start: number[] = [];

  constructor(count: number, base: number, spans: Span[], pixels: (size: number) => number) {
    this.count = count;
    this.base = base;
    let end = 0;
    let position = 0;
    for (const [first, last, size, hidden] of spans) {
      const px = hidden ? 0 : size === null ? base : pixels(size);
      position += (first - end) * base;
      this.#first.push(first);
      this.#last.push(last);
      this.#size.push(px);
      this.#start.push(position);
      position += (last - first + 1) * px;
      end = last + 1;
    }
    this.total = position + (count - end) * base;
  }

  /** The last entry that is not above `value`, or -1. */
  #find(list: number[], value: number): number {
    let low = 0;
    let high = list.length;
    while (low < high) {
      const middle = (low + high) >> 1;
      if (list[middle] <= value) low = middle + 1;
      else high = middle;
    }
    return low - 1;
  }

  offset(index: number): number {
    const at = this.#find(this.#first, index);
    if (at < 0) return index * this.base;
    const inside = Math.min(index, this.#last[at] + 1) - this.#first[at];
    return this.#start[at] + inside * this.#size[at] + Math.max(0, index - this.#last[at] - 1) * this.base;
  }

  size(index: number): number {
    const at = this.#find(this.#first, index);
    return at >= 0 && index <= this.#last[at] ? this.#size[at] : this.base;
  }

  /** The row or column at a position. */
  at(position: number): number {
    if (position <= 0) return this.next(0, 1);
    const span = this.#find(this.#start, position);
    let index: number;
    if (span < 0) {
      index = Math.floor(position / this.base);
    } else {
      const count = this.#last[span] - this.#first[span] + 1;
      const length = count * this.#size[span];
      const into = position - this.#start[span];
      index =
        into < length
          ? this.#first[span] + Math.floor(into / this.#size[span])
          : this.#last[span] + 1 + Math.floor((into - length) / this.base);
    }
    return Math.min(index, this.count - 1);
  }

  /** `index`, or the nearest visible one in the direction. Returns `index` if there is none. */
  next(index: number, step: 1 | -1): number {
    let now = index;
    while (now >= 0 && now < this.count && this.size(now) === 0) {
      const at = this.#find(this.#first, now);
      now = step > 0 ? this.#last[at] + 1 : this.#first[at] - 1;
    }
    return now >= 0 && now < this.count ? now : index;
  }
}

export const columnPixels = (width: number) => Math.round(width * 7);
export const rowPixels = (points: number) => Math.round((points * 4) / 3);
