import { expect, test } from 'vitest';
import { threadProgress } from './buckets.js';

test('thread progress: resolved ones without verdicts, else verdicts, a resolved unjudged one counting', () => {
  const since = { resolved: 1, threads: 3 };
  const t = (resolved: boolean, state?: string) => ({
    resolved,
    ...(state ? { verdict: { state } } : {}),
  });
  expect(threadProgress({ since, threads: [t(true), t(false), t(false)] })).toEqual({
    done: 1,
    of: 3,
    by: 'resolved',
  });
  expect(
    threadProgress({ since, threads: [t(false, 'partly'), t(true), t(false, 'not')] }),
  ).toEqual({ done: 2, of: 3, by: 'verdicts' });
});
