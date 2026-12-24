import { expect, test } from 'vitest';
import { firstView } from './firstView';

test('Markdown opens as the setting says, unless it is too long to draw', () => {
  expect(firstView('a.md', 10, 'rendered')).toBe('rendered');
  expect(firstView('a.md', 10, 'source')).toBe('edit');
  expect(firstView('a.md', 1_000_001, 'rendered')).toBe('edit');
  expect(firstView('a.ts', 10, 'rendered')).toBe('edit');
});
