import type { Fill, Theme } from './types';

/** Resolves colours such as `accent1;lumMod=75000` with a theme. See `model.rs`. */

type Rgb = [number, number, number];

const clamp = (v: number) => Math.min(1, Math.max(0, v));
const linear = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const gamma = (v: number) => (v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055);

function toHsl([r, g, b]: Rgb): Rgb {
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  const d = max - min;
  if (!d) return [0, 0, l];
  const s = d / (1 - Math.abs(2 * l - 1));
  const h = max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h / 6, s, l];
}

function toRgb([h, s, l]: Rgb): Rgb {
  const part = (n: number) => {
    const k = (n + h * 12) % 12;
    return l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1));
  };
  return [part(0), part(8), part(4)];
}

export function resolve(color: string, theme: Theme, depth = 0): { rgb: Rgb; alpha: number } {
  const [name, ...changes] = color.split(';');
  let rgb: Rgb = [0, 0, 0];
  let alpha = 1;
  if (name.startsWith('#')) {
    rgb = [1, 3, 5].map((i) => parseInt(name.slice(i, i + 2), 16) / 255) as Rgb;
  } else if (theme.colors[name] && depth < 4) {
    ({ rgb, alpha } = resolve(theme.colors[name], theme, depth + 1));
  }
  for (const change of changes) {
    const [kind, raw] = change.split('=');
    const v = Number(raw) / 100_000;
    if (/^(lum|sat|hue)/.test(kind)) {
      const hsl = toHsl(rgb);
      const at = kind.startsWith('hue') ? 0 : kind.startsWith('sat') ? 1 : 2;
      if (kind.endsWith('Mod')) hsl[at] *= v;
      else if (kind === 'hueOff') hsl[0] += Number(raw) / 21_600_000;
      else if (kind.endsWith('Off')) hsl[at] += v;
      else hsl[at] = kind === 'hue' ? Number(raw) / 21_600_000 : v;
      rgb = toRgb([((hsl[0] % 1) + 1) % 1, clamp(hsl[1]), clamp(hsl[2])]);
    } else if (kind === 'tint') {
      rgb = rgb.map((c) => gamma(linear(c) * v + 1 - v)) as Rgb;
    } else if (kind === 'shade') {
      rgb = rgb.map((c) => gamma(linear(c) * v)) as Rgb;
    } else if (kind === 'alpha') alpha = v;
    else if (kind === 'alphaMod') alpha *= v;
    else if (kind === 'alphaOff') alpha += v;
    else if (kind === 'inv') rgb = rgb.map((c) => gamma(1 - linear(c))) as Rgb;
    else if (kind === 'gray') {
      const y = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
      rgb = [y, y, y];
    }
  }
  return { rgb: rgb.map(clamp) as Rgb, alpha: clamp(alpha) };
}

export function css(color: string, theme: Theme): string {
  const { rgb, alpha } = resolve(color, theme);
  const parts = rgb.map((c) => Math.round(c * 255));
  if (alpha < 1) return `rgb(${parts.join(' ')} / ${Math.round(alpha * 1000) / 10}%)`;
  return '#' + parts.map((p) => p.toString(16).padStart(2, '0')).join('');
}

/** A slide background as CSS. `url` makes the address of a picture. */
export function backgroundCss(fill: Fill, theme: Theme, url: (media: string) => string): string {
  if (fill.kind === 'solid') return `background:${css(fill.color, theme)}`;
  if (fill.kind === 'image') return `background:url("${url(fill.media)}") center/100% 100% no-repeat`;
  if (fill.kind === 'none') return 'background:#fff';
  const stops = fill.stops.map(([at, color]) => `${css(color, theme)} ${Math.round(at * 1000) / 10}%`);
  return fill.radial
    ? `background:radial-gradient(farthest-corner,${stops.join(',')})`
    : `background:linear-gradient(${fill.angle + 90}deg,${stops.join(',')})`;
}

const NAMES: [string, string][] = [
  ['lt1', 'Background'],
  ['dk1', 'Text'],
  ['lt2', 'Background 2'],
  ['dk2', 'Text 2'],
  ['accent1', 'Accent 1'],
  ['accent2', 'Accent 2'],
  ['accent3', 'Accent 3'],
  ['accent4', 'Accent 4'],
  ['accent5', 'Accent 5'],
  ['accent6', 'Accent 6'],
];
const TINTS: [string, string][] = [
  ['', ''],
  [';lumMod=40000;lumOff=60000', ', lighter'],
  [';lumMod=75000', ', darker'],
];

/** Theme colours for the colour panel. They follow the theme when it changes. */
export const themeSwatches = (theme: Theme) =>
  TINTS.map(([change, suffix]) =>
    NAMES.map(([name, label]) => ({
      value: name + change,
      css: css(name + change, theme),
      label: label + suffix,
    })),
  );
