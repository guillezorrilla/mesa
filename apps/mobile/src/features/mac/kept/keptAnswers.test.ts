import { callResults, type PhoneDetail, type PhoneRow } from '@mesa/core/phone';
import { memoryFiles } from '@mesa/core/testing';
import { expect, test } from 'vitest';
import { type MacRead, readQueue } from '../tryCall';
import { refreshRead } from '../useMacRead';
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

test('a saved refresh uses the latest answer and ignores a slower superseded read', async () => {
  const refresh = refreshRead<MacRead<number>>(Promise.resolve({ result: 1, keptAt: 10 }));
  const afterMark = () => refresh(Promise.resolve({ result: 3 }));
  await refresh(Promise.resolve({ result: 2 }));
  const slow = Promise.withResolvers<MacRead<number>>();
  const older = refresh(slow.promise);
  const fresh = await afterMark();
  expect(fresh?.answer).toMatchObject({ status: 'fulfilled', value: { result: 3 } });
  slow.resolve({ result: 2 });
  expect(await older).toBeUndefined();
  const failed = await refresh(Promise.resolve({ error: 'offline' }));
  expect(await failed?.answer).toEqual({ result: 3, error: 'offline' });
});

test('changes during a session read share one trailing read with the latest fallback', async () => {
  const queue = readQueue<number>();
  const kept = Promise.resolve(1);
  const active = Promise.withResolvers<number>();
  const seen: Promise<number>[] = [];
  queue.ask(kept, () => active.promise);
  const again = () =>
    queue.ask(kept, (last) => {
      seen.push(last);
      return Promise.resolve(3);
    });
  again();
  again();
  expect(seen).toHaveLength(0);
  active.resolve(2);
  await active.promise;
  expect(seen).toHaveLength(1);
  expect(await seen[0]).toBe(2);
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
    expect(texts.size).toBe(0);
  }
  const broken = keptAnswers(
    () => {
      throw new Error('unavailable');
    },
    () => 1,
  );
  expect(broken.get('mac-a', { method: 'sessions' })).toBeUndefined();
  expect(() => broken.drop('mac-a')).toThrow('unavailable');
});

test('failed removal allows a fresh answer but unpairing must retry cleanup', () => {
  const texts = new Map([['answer-mac-a-sessions.json', 'invalid']]);
  const files = memoryFiles(texts);
  let locked = true;
  const answers = keptAnswers(
    (name) => {
      const file = files.open(name);
      if (locked)
        file.delete = () => {
          throw new Error('locked');
        };
      return file;
    },
    () => 1,
  );
  expect(answers.get('mac-a', { method: 'sessions' })).toBeUndefined();
  answers.keep('mac-a', { method: 'sessions' }, { rows: [row] });
  expect(run(texts).get('mac-a', { method: 'sessions' })?.result.rows).toEqual([row]);
  expect(() => answers.drop('mac-a')).toThrow('locked');
  locked = false;
  answers.drop('mac-a');
  expect(texts.size).toBe(0);
});

test('one Mac keeps at most 1 MB: an answer over its part leaves no file', () => {
  const texts = new Map<string, string>();
  const rows = Array.from({ length: 2000 }, () => row);
  const answers = run(texts);
  answers.keep('mac-a', { method: 'sessions' }, { rows });
  expect(answers.get('mac-a', { method: 'sessions' })).toBeUndefined();
  expect(texts.size).toBe(0);
});
