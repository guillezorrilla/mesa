import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, expect, test, vi } from 'vitest';
import { tempDir } from '../testing/index.js';
import { liveTail } from './live-tail.js';

afterEach(() => {
  vi.useRealTimers();
});

/** What a full read of the last `bytes` gives: tailLines' lines, but the empty one after the last newline. */

test('kept values are frozen', () => {
  const file = join(tempDir('live-tail-'), 'tide.jsonl');
  writeFileSync(file, 'alpha\nbrav');
  const [whole, partial] = liveTail(file, 1 << 10, (line) => ({ line })).values;
  expect(Object.isFrozen(whole)).toBe(true);
  expect(Object.isFrozen(partial)).toBe(true);
});
