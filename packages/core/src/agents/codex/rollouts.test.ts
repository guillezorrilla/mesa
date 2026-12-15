import { expect, test } from 'vitest';
import { codexWorld, tempDir } from '../../testing/index.js';
import { codexSessionId } from './rollouts.js';

const OPENED = '2026-09-24T12:00:00.000Z';
const FOLDER = '/src/lantern-cove';
const [A, B, C] = [
  '01a0e14e-be41-72f1-a81b-e25d2198602a',
  '01a0e14f-0000-7000-8000-000000000002',
  '01a0e150-0000-7000-8000-000000000003',
];

/** The thread for a window opened at OPENED in FOLDER, none of `taken` held. */
const idFor = (codex: ReturnType<typeof codexWorld>, taken: string[] = []) =>
  codexSessionId(
    { env: codex.env, home: tempDir() },
    { folder: FOLDER, since: OPENED },
    new Set(taken),
  );

test('the thread is the newest interactive one started in the folder after the window opened', () => {
  const codex = codexWorld();
  expect(idFor(codex)).toBeUndefined();
  codex.rollout({ id: A, cwd: FOLDER, startedAt: '2026-09-24T12:00:01.500Z' });
  expect(idFor(codex)).toBe(A);
  codex.rollout({ id: B, cwd: FOLDER, startedAt: '2026-09-24T12:03:00.000Z' });
  expect(idFor(codex)).toBe(B);
  // One another session holds is not this one's.
  expect(idFor(codex, [B])).toBe(A);
});

test('a thread in another folder, started before the window or after the stop, or headless is not it', () => {
  const codex = codexWorld();
  codex.rollout({ id: A, cwd: '/src/tide', startedAt: '2026-09-24T12:00:02.000Z' });
  codex.rollout({
    id: B,
    cwd: FOLDER,
    startedAt: '2026-09-24T11:59:59.000Z',
    writtenAt: '2026-09-24T12:01:00.000Z',
  });
  codex.rollout({
    id: C,
    cwd: FOLDER,
    startedAt: '2026-09-24T12:00:03.000Z',
    originator: 'codex_exec',
  });
  expect(idFor(codex)).toBeUndefined();
  codex.rollout({ id: A, cwd: FOLDER, startedAt: '2026-09-24T12:30:00.000Z' });
  const stopped = { folder: FOLDER, since: OPENED, until: '2026-09-24T12:10:00.000Z' };
  expect(codexSessionId({ env: codex.env, home: tempDir() }, stopped, new Set())).toBeUndefined();
});

test('a thread started after midnight is in the next day folder', () => {
  const codex = codexWorld();
  const late = '2026-09-24T23:59:58.000Z';
  codex.rollout({ id: A, cwd: FOLDER, startedAt: '2026-09-25T00:00:40.000Z' });
  expect(
    codexSessionId({ env: codex.env, home: tempDir() }, { folder: FOLDER, since: late }, new Set()),
  ).toBe(A);
});

test('a rollout with shell syntax instead of a thread UUID is ignored', () => {
  const codex = codexWorld();
  codex.rollout({ id: 'x; echo injected', cwd: FOLDER, startedAt: '2026-09-24T12:00:02.000Z' });
  expect(idFor(codex)).toBeUndefined();
});
