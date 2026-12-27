import { expect, test } from 'vitest';
import { callsText } from './callsText';

test('the calls copy as plain text, a timeout and a redial each on its own line', () => {
  const at = Date.parse('2026-12-25T12:00:00Z');
  const call = { kind: 'call', at, method: 'sessions', path: 'lan' } as const;
  expect(
    callsText('relay', [
      { ...call, ms: 42, outcome: 'answered' },
      { kind: 'redial', at, lost: 'direct', times: 2 },
      { ...call, method: 'inbox', ms: 10_000, path: 'relay', outcome: 'timeout' },
    ]),
  ).toBe(
    [
      'Path: Relay',
      'Usual time of a call: 42 ms',
      'Newest calls first:',
      '2026-12-25T12:00:00.000Z  sessions  42 ms  Direct (LAN)  answered',
      '2026-12-25T12:00:00.000Z  Dialed again: the direct connection closed, 2 times',
      '2026-12-25T12:00:00.000Z  inbox  10000 ms  Relay  no answer in time',
    ].join('\n'),
  );
});
