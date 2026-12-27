import type { PhoneRow } from '@mesa/core/phone';
import { expect, test } from 'vitest';
import { projectChoices } from '../../lib/projectChoices';
import {
  applyUpdates,
  matchesFilter,
  mergeListings,
  offeredFilter,
  placeOf,
  type RowFilter,
} from './agentRows';

const filterRows = <R extends PhoneRow>(rows: readonly R[], filter: RowFilter) =>
  rows.filter((each) => matchesFilter(each, filter));

const row = (id: string, state: string, more: Partial<PhoneRow> = {}): PhoneRow => ({
  id,
  title: `Session ${id}`,
  project: 'mesa',
  state,
  since: '2026-11-11T00:00:00.000Z',
  context: null,
  unread: false,
  ...more,
});

test("updates change rows, drop gone ones, add new ones, and take the Mac's order", () => {
  const rows = [row('a', 'working'), row('b', 'idle'), row('d', 'idle')];
  const next = applyUpdates(rows, [
    {
      kind: 'update',
      rows: [row('d', 'waiting-question'), row('c', 'working')],
      gone: ['b'],
      order: ['d', 'a', 'c'],
    },
  ]);
  expect(next.map((r) => [r.id, r.state])).toEqual([
    ['d', 'waiting-question'],
    ['a', 'working'],
    ['c', 'working'],
  ]);
  // A mark made on the phone gives no order: the row changes where it is.
  const marked = applyUpdates(next, [
    { kind: 'update', rows: [row('a', 'working', { unread: true })], gone: [], order: [] },
  ]);
  expect(marked.map((r) => [r.id, r.unread])).toEqual([
    ['d', false],
    ['a', true],
    ['c', false],
  ]);
});

test('the filter matches title, project or ask, one project, and unread only', () => {
  const rows = [
    row('a', 'idle', { title: 'Login fix', unread: true }),
    row('b', 'idle', { project: 'cinder' }),
    row('w', 'waiting-question', { ask: 'Which harbour chart?' }),
  ];
  expect(filterRows(rows, { query: 'harbour', unreadOnly: false }).map((r) => r.id)).toEqual(['w']);
  expect(filterRows(rows, { query: 'login', unreadOnly: false }).map((r) => r.id)).toEqual(['a']);
  expect(filterRows(rows, { query: 'CINDER', unreadOnly: false }).map((r) => r.id)).toEqual(['b']);
  expect(
    filterRows(rows, { query: '', project: 'cinder', unreadOnly: false }).map((r) => r.id),
  ).toEqual(['b']);
  expect(filterRows(rows, { query: '', unreadOnly: true }).map((r) => r.id)).toEqual(['a']);
});

test('the project picker lists each project by its label with its count, General in words', () => {
  const rows = [
    row('a', 'idle'),
    row('b', 'idle', { project: 'cinder' }),
    row('c', 'idle', { project: '__mesa_general__' }),
    row('d', 'idle', { project: null }),
    row('e', 'idle'),
  ];
  expect(projectChoices(rows)).toEqual([
    { value: 'cinder', label: 'cinder', count: 1 },
    { value: '__mesa_general__', label: 'General', count: 1 },
    { value: 'mesa', label: 'mesa', count: 2 },
  ]);
  expect(filterRows(rows, { query: 'general', unreadOnly: false }).map((r) => r.id)).toEqual(['c']);
});

test("several Macs' rows merge in pairing order, each with its own updates, and the Mac filter keeps one", () => {
  const listings = [
    { mac: 'studio', rows: [row('a', 'working')], at: 10 },
    { mac: 'laptop', rows: [row('b', 'idle')], at: 10 },
  ];
  const updates = [
    {
      kind: 'update' as const,
      mac: 'laptop',
      at: 20,
      rows: [row('b', 'done')],
      gone: [],
      order: [],
    },
    {
      kind: 'update' as const,
      mac: 'studio',
      at: 5,
      rows: [row('a', 'done')],
      gone: [],
      order: [],
    },
  ];
  const merged = mergeListings(listings, updates);
  expect(merged.map((r) => [r.mac, r.id, r.state])).toEqual([
    ['studio', 'a', 'working'],
    ['laptop', 'b', 'done'],
  ]);
  expect(
    filterRows(merged, { query: '', unreadOnly: false, mac: 'laptop' }).map((r) => r.id),
  ).toEqual(['b']);
});

test('a row names its Mac only among several', () => {
  expect(placeOf('mesa', 'Studio')).toEqual(['mesa on Studio']);
  expect(placeOf(null, 'Studio')).toEqual(['Studio']);
  expect(placeOf('mesa')).toEqual(['mesa']);
  expect(placeOf(null)).toEqual([]);
  expect(placeOf('__mesa_general__')).toEqual(['General']);
});

test('a filter keeps only the choices still offered: a known project, a Mac among several', () => {
  const filter = { query: 'x', unreadOnly: true, project: 'tide-pool', mac: 'm1' };
  const macs = [{ id: 'm1' }, { id: 'm2' }];
  expect(offeredFilter(filter, ['tide-pool'], macs)).toEqual(filter);
  expect(offeredFilter(filter, ['other'], [{ id: 'm1' }])).toEqual({
    query: 'x',
    unreadOnly: true,
    project: undefined,
    mac: undefined,
  });
});
