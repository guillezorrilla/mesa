import type { ListedTicket, TrackerScopes, TrackerTickets } from '@mesa/core';
import { expect, test } from 'vitest';
import { createClient } from '@/lib/client';
import { envelope, fakeBridge } from '@/lib/testing';

const ticket: ListedTicket = {
  id: 'jira:HBR-1',
  provider: 'jira',
  key: 'HBR-1',
  summary: 'Tide chart shows UTC',
  status: 'In Review',
  category: 'indeterminate',
  url: 'https://tide.example.com/browse/HBR-1',
  mine: true,
  scope: { id: 'jira:site-1/10001', key: 'HBR', name: 'Harbour', site: 'Tide' },
  sprint: { id: '7', name: 'Tide 7' },
  epic: null,
  sessions: [{ id: 'ab12cd34', project: 'lantern-cove', state: 'working' }],
};
const next = '{"site-1":"t2"}';

test('the client reads the tickets of every tracker, with one that failed, and asks for the page after', async () => {
  const trackers: TrackerTickets[] = [
    { tracker: 'jira', more: true, next },
    {
      tracker: 'linear',
      more: false,
      next: null,
      error: 'Linear is not connected',
      connect: 'linear',
    },
  ];
  const { bridge, calls } = fakeBridge({
    tickets: () => envelope({ trackers, tickets: [ticket] }),
  });
  const client = createClient(bridge);
  const all = await client.call('tickets.all', {});
  if (!all.ok) throw new Error('the list did not read');
  expect(all.data.tickets[0]?.sessions[0]?.state).toBe('working');
  expect(all.data.tickets[0]?.scope.id).toBe('jira:site-1/10001');
  expect(all.data.trackers.find((entry) => entry.error)?.connect).toBe('linear');

  await client.call('tickets.all', { tracker: 'jira', withSession: true, mine: true, after: next });
  await client.call('tickets.all', { view: '-late tides' });
  expect(calls.map((args) => args.slice(1))).toEqual([
    ['tickets'],
    ['tickets', '--tracker', 'jira', '--with-session', '--mine', `--after=${next}`],
    ['tickets', '--view=-late tides'],
  ]);
});

test('the client reads the scopes of each tracker', async () => {
  const trackers: TrackerScopes[] = [{ tracker: 'jira', scopes: [ticket.scope], more: false }];
  const { bridge, calls } = fakeBridge({ 'tickets scopes': () => envelope({ trackers }) });
  const read = await createClient(bridge).call('tickets.scopes', { search: ' harb ' });
  if (!read.ok) throw new Error('the scopes did not read');
  expect(read.data.trackers[0]?.scopes[0]?.name).toBe('Harbour');
  await createClient(bridge).call('tickets.scopes', { within: ticket.scope.id });
  expect(calls.map((args) => args.slice(1))).toEqual([
    ['tickets', 'scopes', '--search', 'harb'],
    ['tickets', 'scopes', '--in=jira:site-1/10001'],
  ]);
});
