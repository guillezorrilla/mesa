import { spawn } from 'node:child_process';
import { existsSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';
import { lockDeps, sequentialIds, tempDir } from '../../testing/index.js';
import { sessionStore } from '../record/store.js';

/** A profile with its vault laid out and one claude session open in a fake tmux. */

test('a record update waits for its lock and, while another holds it, is refused', () => {
  const dir = join(tempDir(), 'sessions');
  const store = sessionStore({ dir, newId: sequentialIds(), lock: lockDeps() });
  const record = store.create(() => ({
    kind: 'interactive',
    project: 'lantern-cove',
    agent: 'claude',
    tmux: { socket: 'mesa-default', session: 'lantern-cove', window: 'claude-x' },
    startedAt: '2026-09-24T12:00:00.000Z',
    lastState: { state: 'idle', confidence: 0.6, at: '2026-09-24T12:00:00.000Z', source: 'mesa' },
  }));
  // A function patch sees the record as it is now.
  store.update(record.id, { lastOutput: 'first' });
  const seen = store.update(record.id, (current) => ({ lastOutput: `${current.lastOutput} then` }));
  expect(seen.lastOutput).toBe('first then');
  // Another process holds the lock (its token is not ours).
  writeFileSync(join(dir, `${record.id}.json.lock`), 'another holder');
  expect(() => store.update(record.id, { lastOutput: 'blocked' })).toThrow(
    expect.objectContaining({ code: 'locked' }),
  );
  expect(store.get(record.id).lastOutput).toBe('first then');
});

test('a function patch runs under the lock; an update waits while another process holds it', async () => {
  const dir = join(tempDir(), 'sessions');
  const store = sessionStore({ dir, newId: sequentialIds(), lock: lockDeps() });
  const record = store.create(() => ({
    kind: 'interactive',
    project: 'lantern-cove',
    agent: 'claude',
    tmux: { socket: 'mesa-default', session: 'lantern-cove', window: 'claude-x' },
    startedAt: '2026-09-24T12:00:00.000Z',
    lastState: { state: 'idle', confidence: 0.6, at: '2026-09-24T12:00:00.000Z', source: 'mesa' },
  }));
  const lock = join(dir, `${record.id}.json.lock`);
  let held = false;
  store.update(record.id, () => {
    held = existsSync(lock);
    return {};
  });
  expect(held).toBe(true);
  expect(existsSync(lock)).toBe(false);

  // Another process holds it for about 100 ms, then lets go: the update waits and lands.
  writeFileSync(lock, 'another process');
  const release = spawn('sh', ['-c', `sleep 0.1; rm ${lock}`]);
  await new Promise((resolve) => release.on('spawn', resolve));
  expect(store.update(record.id, { lastOutput: 'waited' }).lastOutput).toBe('waited');
  await new Promise((resolve) => release.on('exit', resolve));
  // Removing waits for it too, and refuses while another holds it.
  writeFileSync(lock, 'another process');
  expect(() => store.remove(record.id)).toThrow(expect.objectContaining({ code: 'locked' }));
  rmSync(lock);
  store.remove(record.id);
  expect(store.find(record.id)).toBeUndefined();
});
