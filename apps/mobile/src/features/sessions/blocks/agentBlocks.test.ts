import type { PhoneRow } from '@mesa/core/phone';
import { expect, test } from 'vitest';
import {
  type Block,
  blocksOf,
  crewPicks,
  filterBlocks,
  groupBlocks,
  isGate,
  needsYouCount,
} from './agentBlocks';

const at = (minutesAgo: number) =>
  new Date(Date.UTC(2026, 10, 11, 12) - minutesAgo * 60_000).toISOString();
type Row = PhoneRow & { mac?: string };
const row = (id: string, state: string, more: Partial<Row> = {}): Row => ({
  id,
  title: `Session ${id}`,
  project: 'mesa',
  state,
  since: at(0),
  context: null,
  unread: false,
  ...more,
});
const gate = { id: 'g-1', question: 'Metres?', options: ['m'], task: 'Tides', coordinator: 'a' };
const shape = (blocks: readonly Block[]) =>
  blocks.map((block) => [block.row.id, block.workers.map((worker) => worker.id)]);
const ids = (rows: readonly Row[]) =>
  groupBlocks(blocksOf(rows)).map((s) => [s.key, s.data.map((b) => (isGate(b) ? b.id : b.row.id))]);

test('a coordinator and its workers are one block, a worker of a worker in it too', () => {
  const rows = [
    row('w1', 'done', { parent: 'c' }),
    row('c', 'working'),
    row('w2', 'working', { parent: 'c' }),
    row('w3', 'queued', { parent: 'w2' }),
    row('alone', 'done'),
  ];
  expect(shape(blocksOf(rows))).toEqual([
    ['c', ['w1', 'w2', 'w3']],
    ['alone', []],
  ]);
});

test('a row stands alone without a parent, with one not listed, on another Mac, or in a loop', () => {
  const rows = [
    row('a', 'idle'),
    row('b', 'idle', { parent: 'gone' }),
    row('c', 'idle', { parent: 'a', mac: 'studio' }),
    row('x', 'idle', { parent: 'y' }),
    row('y', 'idle', { parent: 'x' }),
  ];
  expect(shape(blocksOf(rows)).map(([id, workers]) => [id, workers?.length])).toEqual(
    ['a', 'b', 'c', 'x', 'y'].map((id) => [id, 0]),
  );
});

test('a block sits in the group of its most urgent member, latest active first', () => {
  const crew = (id: string, worker: string, since = at(5)) => [
    row(id, 'idle'),
    row(`${id}1`, worker, { parent: id, since }),
  ];
  expect(
    ids([
      ...crew('done', 'done'),
      ...crew('busy', 'queued'),
      ...crew('asks', 'waiting-question', at(9)),
      row('new', 'waiting-permission', { since: at(1) }),
      row('old', 'done', { since: at(60) }),
    ]),
  ).toEqual([
    ['needs-you', ['new', 'asks']],
    ['working', ['busy']],
    ['done', ['done', 'old']],
  ]);
  expect(ids([row('b', 'done'), row('a', 'done')])).toEqual([['done', ['a', 'b']]]);
});

test('Needs you counts each open gate and each waiting session once, gates first', () => {
  const rows = [
    row('c', 'working'),
    row('w1', 'waiting-question', { parent: 'c' }),
    row('w2', 'waiting-permission', { parent: 'c', report: { kind: 'failed' } }),
    row('w3', 'done', { parent: 'c', unread: true }),
    row('d', 'done'),
  ];
  expect(needsYouCount(rows, [gate])).toBe(3);
  expect(needsYouCount([], [])).toBe(0);
  const [first, done] = groupBlocks(blocksOf(rows), [gate]);
  expect(first).toMatchObject({ key: 'needs-you', count: 3 });
  expect(first?.data.map(isGate)).toEqual([true, false]);
  expect(done).toMatchObject({ key: 'done', count: 1 });
  expect(groupBlocks([], [gate]).map((s) => s.key)).toEqual(['needs-you']);
});

test('a filter that matches only a worker shows it under its parent, the crew opened', () => {
  const blocks = blocksOf([
    row('c', 'working'),
    row('w1', 'done', { parent: 'c', title: 'Harbour chart', unread: true }),
    row('w2', 'done', { parent: 'c' }),
    row('d', 'done'),
  ]);
  const found = [{ row: { id: 'c' }, workers: [{ id: 'w1' }, { id: 'w2' }], found: true }];
  expect(filterBlocks(blocks, { query: 'harbour', unreadOnly: false })).toMatchObject(found);
  expect(filterBlocks(blocks, { query: '', unreadOnly: true })).toMatchObject(found);
  expect(filterBlocks(blocks, { query: 'session c', unreadOnly: false })[0]?.found).toBeUndefined();
  expect(shape(filterBlocks(blocks, { query: '', unreadOnly: false }))).toEqual(shape(blocks));
});

test('folding a search hit lasts for that filter only and keeps the normal choice', () => {
  const search = { query: 'harbour', unreadOnly: false };
  const folded = {
    ...crewPicks(search),
    normal: new Map([[':c', true]]),
    found: new Map([[':c', false]]),
  };
  expect(crewPicks({ ...search }, folded).found.get(':c')).toBe(false);
  const cleared = crewPicks({ query: '', unreadOnly: false }, folded);
  expect(cleared.normal.get(':c')).toBe(true);
  expect(crewPicks(search, cleared).found.size).toBe(0);
  expect(crewPicks({ ...search, query: 'buoy' }, folded).found.size).toBe(0);
  expect(crewPicks({ ...search, unreadOnly: true }, folded).found.size).toBe(0);
});
