export const PAGE_SIZES = [
  { name: 'A4', width: 210, height: 297 },
  { name: 'A3', width: 297, height: 420 },
  { name: 'A5', width: 148, height: 210 },
  { name: 'Letter', width: 215.9, height: 279.4 },
  { name: 'Legal', width: 215.9, height: 355.6 },
];

export const MARGINS = [
  { name: 'Normal', all: [25.4, 25.4, 25.4, 25.4] },
  { name: 'Narrow', all: [12.7, 12.7, 12.7, 12.7] },
  { name: 'Moderate', all: [25.4, 19.05, 25.4, 19.05] },
  { name: 'Wide', all: [25.4, 50.8, 25.4, 50.8] },
];

/** Completes what people usually type, and refuses anything but web, mail and bookmark links. */
export function normaliseLink(input: string): string | null {
  const value = input.trim();
  if (!value || /\s/.test(value)) return null;
  if (/^(https?:\/\/|mailto:).+/i.test(value) || /^#.+/.test(value)) return value;
  if (/^[a-z][a-z0-9+.-]*:/i.test(value) && !/^[\w.-]+:\d+/.test(value)) return null;
  if (/^[^@/]+@[^@/]+\.[^@/]+$/.test(value)) return `mailto:${value}`;
  return /^[^/]+\.[^/]{2,}/.test(value) || value.startsWith('localhost') ? `https://${value}` : null;
}
