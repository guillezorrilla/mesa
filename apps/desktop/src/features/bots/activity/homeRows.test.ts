import type { ChatActivity, ChatItem } from '@mesa/core';
import { expect, test } from 'vitest';
import { type HomeRow, homeRows, runRows } from './homeRows';

const at = (minute: number, second = 0) =>
  new Date(Date.UTC(2026, 11, 15, 9, minute, second)).toISOString();
const said = (from: 'you' | 'agent', text: string, when: string): ChatItem => ({
  id: text,
  at: when,
  text,
  from,
});
const steps = (id: string, when: string): ChatItem => ({
  id,
  at: when,
  text: 'Ran a command',
  from: 'steps',
  steps: [],
});
const item = { id: 't-1', number: 41, title: 'Tides' };
const entry = (kind: 'added' | 'state' | 'started', when: string): ChatActivity => ({
  id: `41:${kind}`,
  at: when,
  kind,
  to: 'running',
  item,
});
const run = (id: string, when: string): ChatActivity => ({
  id: `run:${id}`,
  at: when,
  kind: 'run',
  source: 'Scheduled',
  rule: 'morning-digest',
});
const shape = (rows: readonly HomeRow[] | undefined) =>
  rows?.map((row) =>
    row.kind === 'message'
      ? row.message.text
      : row.kind === 'entry'
        ? row.entry.kind
        : row.kind === 'run'
          ? `${row.run.id} ${row.prompt ?? ''}`.trim()
          : `worked ${row.seconds}: ${row.items.length}`,
  );

const messages = [
  said('you', 'What changed?', at(0, 2)),
  steps('s1', at(0, 5)),
  said('agent', 'Looking', at(0, 20)),
  steps('s2', at(0, 30)),
  said('agent', 'Nothing', at(0, 50)),
  said('you', 'Thanks', at(5)),
  said('agent', 'Sure', at(5, 3)),
];
const activity = [
  entry('added', at(0, 10)),
  // As Mesa writes them: the move, then the worker that made it.
  entry('state', at(0, 12)),
  entry('started', at(0, 13)),
  run('a', at(0)),
];

test('a run takes the prompt it typed, and a finished turn folds its work before its reply', () => {
  const rows = homeRows(messages, activity, false);
  expect(shape(rows)).toEqual([
    'run:a What changed?',
    'added',
    'started',
    'worked 48: 3',
    'Nothing',
    'Thanks',
    'Sure',
  ]);
  expect(shape(runRows(rows, 'a'))).toEqual([
    'run:a What changed?',
    'added',
    'started',
    'worked 48: 3',
    'Nothing',
  ]);
  expect(runRows(rows, 'b')).toBeUndefined();
});

test('the turn at work stays open, with what happens in its place', () => {
  const rows = homeRows(messages.slice(0, 4), activity, true);
  expect(shape(rows)).toEqual([
    'run:a What changed?',
    'Ran a command',
    'added',
    'started',
    'Looking',
    'Ran a command',
  ]);
});
