import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';
import { lockDeps, tempDir } from '../testing/index.js';
import { lockedBy, withLockSync } from './lock-file.js';

const DEAD = 101;
const deadToken = '00000000-0000-4000-8000-000000000101';
const busy = (lock: string) => () => lockedBy('the test file', lock, 'test');

/** A lock file another process holds: pid 101, which `alive` decides is running or not. */
function heldLock() {
  const lock = join(tempDir(), 'state.lock');
  const record = JSON.stringify({
    pid: DEAD,
    startedAt: '2026-09-24T11:00:00.000Z',
    token: deadToken,
  });
  writeFileSync(lock, record);
  return { lock, record };
}

test('a live holder blocks: the lock is busy and its file stays', () => {
  const { lock, record } = heldLock();
  const error = (() => {
    try {
      return withLockSync(lockDeps(), lock, () => 'ran', busy(lock), 2);
    } catch (thrown) {
      return thrown;
    }
  })();
  expect(error).toMatchObject({ code: 'locked', details: { reason: 'test' } });
  expect(readFileSync(lock, 'utf8')).toBe(record);
});
