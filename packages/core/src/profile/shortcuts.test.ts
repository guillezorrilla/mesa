import { expect, test } from 'vitest';
import {
  bindingFor,
  DEFAULT_SHORTCUTS,
  shortcutFromKeys,
  unbindTakenDefaults,
  uniqueShortcuts,
  validBinding,
  validShortcut,
} from './shortcuts.js';

test('the app and config agree on canonical keys and reserved combinations', () => {
  expect(
    shortcutFromKeys({ key: 'p', metaKey: true, ctrlKey: false, shiftKey: true, altKey: false }),
  ).toBe('Mod+Shift+P');
  expect(
    shortcutFromKeys({ key: 'q', metaKey: true, ctrlKey: false, shiftKey: false, altKey: false }),
  ).toBeUndefined();
  expect(validShortcut('Mod+Shift+P')).toBe(true);
  expect(validShortcut('Mod+Q')).toBe(false);
});

test('the key of a letter or digit that Option types another character for is its code', () => {
  const held = { metaKey: true, ctrlKey: false, shiftKey: false, altKey: true };
  expect(shortcutFromKeys({ ...held, key: '¡', code: 'Digit1' })).toBe('Mod+Alt+1');
  expect(shortcutFromKeys({ ...held, key: 'Alt', code: 'AltLeft' })).toBeUndefined();
});

test("the bots' nine keys are one shortcut that no other may cross", () => {
  expect(bindingFor('goToBot', 'Mod+Shift+7')).toBe('Mod+Shift+1');
  expect(bindingFor('goToBot', 'Mod+J')).toBeUndefined();
  expect(validBinding('goToBot', 'Mod+Alt+2')).toBe(false);
  expect(uniqueShortcuts(DEFAULT_SHORTCUTS)).toBe(true);
  expect(uniqueShortcuts({ ...DEFAULT_SHORTCUTS, search: 'Mod+Alt+5' })).toBe(false);
  expect(unbindTakenDefaults({ search: 'Mod+Alt+5' })).toEqual({
    search: 'Mod+Alt+5',
    goToBot: '',
  });
});
