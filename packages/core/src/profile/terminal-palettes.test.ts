import { expect, test } from 'vitest';
import {
  lightTerminalOptions,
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

test("a light palette turns a dark agent's near-black rows light and keeps text readable", () => {
  const light = lightTerminalOptions(mesaLight.colors);
  expect(light.minimumContrastRatio).toBe(4.5);
  expect(light.extendedAnsi).toHaveLength(240);
  // 237, the grey Claude Code's dark theme puts behind a prompt, reads as a light grey.
  expect(light.extendedAnsi?.[237 - 16]).toBe('#dddddd');
  // The light half of the ramp, which a light theme draws with, stays as xterm has it.
  expect(light.extendedAnsi?.[255 - 16]).toBe('#eeeeee');
  expect(light.extendedAnsi?.[196 - 16]).toBe('#ff0000');
  expect(lightTerminalOptions(mesaDark.colors)).toEqual({ minimumContrastRatio: 1 });
});
