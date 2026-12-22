import { expect, test } from 'vitest';
import { contextSize, defaultName, offeredName } from './offered-models.js';

const offered = { models: [{ id: 'opus', name: 'Opus 9.1', resolved: 'claude-opus-9-1' }] };

test('a model reads by the name its agent gives it, and one not offered by its own', () => {
  for (const id of ['opus', 'opus[1m]', 'claude-opus-9-1'])
    expect(offeredName(offered, id)).toBe('Opus 9.1');
  expect(offeredName(offered, 'claude-opus-5-5')).toBe('Opus 5.5');
  expect(offeredName(offered, 'gpt-invented')).toBe('gpt-invented');
  expect(offeredName(undefined, 'opus')).toBe('Opus');
});

test('the default says which model it is now, also one no longer offered', () => {
  expect(defaultName({ ...offered, default: 'opus' })).toBe('Default (Opus 9.1)');
  expect(defaultName({ ...offered, default: 'claude-opus-5-5' })).toBe('Default (Opus 5.5)');
  expect(defaultName(undefined)).toBe('Default');
});

test('a context window reads in short', () => {
  expect([1_000_000, 1_050_000, 272_000].map(contextSize)).toEqual(['1M', '1M', '272K']);
});
