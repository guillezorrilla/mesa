import { expect, test } from 'vitest';
import { isLibraryInvitation } from './link.js';

test('only a whole invitation is one', () => {
  expect(isLibraryInvitation('mesa://library#eyJ2IjoxfQ')).toBe(true);
  expect(isLibraryInvitation('https://mesaai.dev/join#eyJ2IjoxfQ')).toBe(true);
  for (const other of [
    'https://mesaai.dev.larkfield.example/join#abc',
    'https://mesaai.dev/join',
    'mesa://library',
    'mesa://library#',
    'mesa://library#a b',
    'mesa://library/x#abc',
    'https://library#abc',
  ])
    expect(isLibraryInvitation(other)).toBe(false);
});
