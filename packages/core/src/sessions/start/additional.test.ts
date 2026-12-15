import { expect, test } from 'vitest';
import { newSession } from '../../testing/index.js';
import { GENERAL_PROJECT } from '../record/general.js';
import { SessionRecordSchema } from '../record/record.js';

test('a record without additional parses unchanged; the schema refuses additional out of place', () => {
  const worktree = { path: '/w/lantern-cove/x', branch: 'x' };
  const base = { ...newSession(), id: 'abcdefgh', events: [], worktree };
  expect(SessionRecordSchema.parse(base)).toEqual(base);
  const tide = { project: 'tide-pool', worktree: { path: '/w/tide-pool/x', branch: 'x' } };
  expect(SessionRecordSchema.safeParse({ ...base, additional: [tide] }).success).toBe(true);
  for (const bad of [
    { ...base, additional: [] },
    { ...base, worktree: undefined, additional: [tide] },
    { ...base, additional: [tide, tide] },
    { ...base, additional: [{ ...tide, project: 'lantern-cove' }] },
    { ...base, project: GENERAL_PROJECT, cwd: '/Users/a', worktree: undefined, additional: [tide] },
  ])
    expect(SessionRecordSchema.safeParse(bad).success).toBe(false);
});
