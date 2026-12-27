import { callResults, type PhoneDetail, type PhoneRow } from '@mesa/core/phone';
import { memoryFiles } from '@mesa/core/testing';
import { expect, test } from 'vitest';
import { keptAnswers } from './keptAnswers';

const row: PhoneRow = {
  id: 's1',
  title: 'Paint the shed',
  project: 'garden',
  state: 'working',
  since: '2026-12-25T10:00:00Z',
  context: null,
  unread: false,
};
const detail = (id: string): PhoneDetail =>
  callResults.session.parse({ row: { ...row, id }, goal: null, replies: [], tail: [] });

/** The answers as a new run of the app over the same files reads them. */
const run = (texts: Map<string, string>, at = 1000) =>
  keptAnswers(memoryFiles(texts).open, () => at);

test('a kept answer is read back with its time by the next run, each Mac its own', () => {
  const texts = new Map<string, string>();
  run(texts).keep('mac-a', { method: 'sessions' }, { rows: [row] });
  const next = run(texts);
  expect(next.get('mac-a', { method: 'sessions' })).toEqual({ at: 1000, result: { rows: [row] } });
  expect(next.get('mac-b', { method: 'sessions' })).toBeUndefined();
});

test('only the session opened last is kept, and no call outside the tabs', () => {
  const texts = new Map<string, string>();
  const answers = run(texts);
  answers.keep('mac-a', { method: 'session' }, detail('s1'));
  answers.keep('mac-a', { method: 'session' }, detail('s2'));
  answers.keep('mac-a', { method: 'mark' }, {});
  expect(answers.get('mac-a', { method: 'session', id: 's1' })).toBeUndefined();
  expect(answers.get('mac-a', { method: 'session', id: 's2' })?.result.row.id).toBe('s2');
  expect([...texts.keys()]).toEqual(['answer-mac-a-session.json']);
});

test('no terminal output is kept with a session', () => {
  const texts = new Map<string, string>();
  run(texts).keep('mac-a', { method: 'session' }, { ...detail('s1'), tail: ['$ cat plan.md'] });
  expect([...texts.values()].join()).not.toContain('plan.md');
});

test("unpairing removes that Mac's files alone, and an answer still on its way is not kept", () => {
  const texts = new Map<string, string>();
  const before = run(texts);
  before.keep('mac-a', { method: 'sessions' }, { rows: [row] });
  before.keep('mac-a', { method: 'session' }, detail('s1'));
  before.keep('mac-b', { method: 'sessions' }, { rows: [row] });
  const answers = run(texts);
  answers.drop('mac-a');
  answers.keep('mac-a', { method: 'sessions' }, { rows: [row] });
  expect([...texts.keys()]).toEqual(['answer-mac-b-sessions.json']);
});

test('an invalid or unreadable answer does not block a fresh read', () => {
  const old = JSON.stringify({ at: 1, result: { rows: [{ id: 's1' }] } });
  for (const text of [old, 'not json', 'null']) {
    const texts = new Map([['answer-mac-a-sessions.json', text]]);
    expect(run(texts).get('mac-a', { method: 'sessions' })).toBeUndefined();
  }
  const broken = keptAnswers(
    () => {
      throw new Error('unavailable');
    },
    () => 1,
  );
  expect(broken.get('mac-a', { method: 'sessions' })).toBeUndefined();
});

test('one Mac keeps at most 1 MB: an answer over its part leaves no file', () => {
  const texts = new Map<string, string>();
  const rows = Array.from({ length: 2000 }, () => row);
  const answers = run(texts);
  answers.keep('mac-a', { method: 'sessions' }, { rows });
  expect(answers.get('mac-a', { method: 'sessions' })).toBeUndefined();
  expect(texts.size).toBe(0);
});
