import { expect, test } from 'vitest';
import { commentPlace, threadProgress } from './buckets.js';

test('thread progress: resolved ones without verdicts, else verdicts, a resolved unjudged one counting', () => {
  const since = { resolved: 1, threads: 3 };
  const t = (resolved: boolean, state?: string) => ({
    mine: true,
    resolved,
    ...(state ? { verdict: { state } } : {}),
  });
  expect(threadProgress({ since, threads: [t(true), t(false), t(false)] })).toEqual({
    done: 1,
    of: 3,
    by: 'resolved',
  });
  const judged = [t(false, 'partly'), t(true), t(false, 'not')];
  const counted = { done: 2, of: 3, by: 'verdicts' };
  expect(threadProgress({ since, threads: judged })).toEqual(counted);
  // Another person's thread is never part of my progress.
  const theirs = { mine: false, resolved: true };
  expect(threadProgress({ since, threads: [...judged, theirs] })).toEqual(counted);
});

test('a place names its line, its range and the old version', () => {
  const at = { path: 'a.ts', line: 7 };
  expect(commentPlace(at)).toBe('a.ts:7');
  expect(commentPlace({ ...at, from: 3, side: 'old' })).toBe('a.ts:3-7 (old)');
  expect(commentPlace({ path: 'a.ts', line: null })).toBe('a.ts');
  expect(commentPlace({ path: null, line: null })).toBe('Review summary');
});
