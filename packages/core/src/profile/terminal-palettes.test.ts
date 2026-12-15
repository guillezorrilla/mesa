import { expect, test } from 'vitest';
import {
  TERMINAL_COLOR,
  TERMINAL_COLOR_KEYS,
  TERMINAL_PRESET_IDS,
  TERMINAL_PRESETS,
  terminalPalette,
} from './terminal-palettes.js';

const { 'mesa-dark': mesaDark, 'mesa-light': mesaLight, dracula } = TERMINAL_PRESETS;

test('the 12 presets each carry all 20 colors as #rrggbb', () => {
  expect(TERMINAL_PRESET_IDS).toHaveLength(12);
  for (const id of TERMINAL_PRESET_IDS) {
    const colors = TERMINAL_PRESETS[id].colors;
    expect(Object.keys(colors)).toEqual([...TERMINAL_COLOR_KEYS]);
    for (const color of Object.values(colors)) expect(color).toMatch(TERMINAL_COLOR);
  }
});

test('follow takes the interface theme, a preset and its alias are fixed, custom is its own', () => {
  expect(terminalPalette({ theme: 'follow' }, true)).toEqual(mesaDark.colors);
  expect(terminalPalette({ theme: 'follow' }, false)).toEqual(mesaLight.colors);
  expect(terminalPalette({ theme: 'dracula' }, false)).toEqual(dracula.colors);
  expect(terminalPalette({ theme: 'dark' }, false)).toEqual(mesaDark.colors);
  expect(terminalPalette({ theme: 'light' }, true)).toEqual(mesaLight.colors);
  const colors = { ...dracula.colors, red: '#123456' };
  expect(terminalPalette({ theme: 'custom', colors }, true)).toEqual(colors);
});
