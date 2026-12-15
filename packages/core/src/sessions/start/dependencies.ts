import { join } from 'node:path';
import { type LockDeps, lockedBy, withLockSync } from '../../lib/lock-file.js';

/**
 * The lock over the sessions in `dir` that dependency edits and queue claims take
 * (`.dependencies.lock`), as the edits read and change several records at once.
 */
export const dependencyLock =
  (dir: string, lock: LockDeps) =>
  <T>(fn: () => T): T => {
    const path = join(dir, '.dependencies.lock');
    return withLockSync(lock, path, fn, () => lockedBy('session dependencies', path, 'session'));
  };
