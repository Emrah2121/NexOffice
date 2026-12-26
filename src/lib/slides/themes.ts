import type { Theme } from './types';

type Look = Omit<Theme, 'part'>;

const theme = (name: string, major: string, minor: string, list: string): Look => {
  const [dk1, lt1, dk2, lt2, accent1, accent2, accent3, accent4, accent5, accent6, hlink] = list
    .split(' ')
    .map((c) => `#${c}`);
  return {
    name,
    major,
    minor,
    colors: {
      dk1,
      lt1,
      dk2,
      lt2,
      accent1,
      accent2,
      accent3,
      accent4,
      accent5,
      accent6,
      hlink,
      folHlink: accent6,
    },
  };
};

/** In dark themes the background colour `lt1` is the dark one, as in dark Office themes. */
export const THEMES: Look[] = [
  theme(
    'NexOffice',
    'Segoe UI Semibold',
    'Segoe UI',
    '1f2430 ffffff 1e3a5f eef2f7 257de0 f47230 00b894 f2a600 ee7fac 6a4ce2 1d63c4',
  ),
  theme(
    'Paper',
    'Georgia',
    'Calibri',
    '2b2722 fffdf8 6b3f2a f3ece0 b4532a 2f6f73 c99a2e 7a8b4f 8c5e8a 4f6d9a 8a3f1c',
  ),
  theme(
    'Forest',
    'Constantia',
    'Corbel',
    '1d2b24 ffffff 1f4d3a edf4ee 2f8f5b d98e04 3f7cac a44a3f 7d9d3c 6c5b9e 1f6f4a',
  ),
  theme(
    'Plum',
    'Century Gothic',
    'Segoe UI',
    '2c2033 ffffff 4b2354 f6f0f8 8e3fa8 e8637a 3d8fd1 f0a93b 4fae8b 5a55c9 7a2f93',
  ),
  theme(
    'Mono',
    'Arial Black',
    'Arial',
    '111111 ffffff 333333 efefef 111111 e4002b 6b6b6b 9c9c9c 2f5d8c c2871e b00020',
  ),
  theme(
    'Harbour',
    'Trebuchet MS',
    'Tahoma',
    '12303b ffffff 0b4f6c e8f3f5 0a7e8c ff7f51 1b998b e3b23c 5b7db1 a5507a 086375',
  ),
  theme(
    'Night',
    'Segoe UI Semibold',
    'Segoe UI',
    'eef2fb 141a2b b9c7ee 232c45 6ea2ff ff9f6e 4fd1a5 ffd166 ff8fb8 a99bff 9cc0ff',
  ),
  theme(
    'Ember',
    'Bahnschrift',
    'Segoe UI',
    'fdf3ec 241a1a f3c9ae 3a2828 ff8a4c ffd05c e86a6a 8bc7b5 c79bf2 f2b8a0 ffb488',
  ),
];
