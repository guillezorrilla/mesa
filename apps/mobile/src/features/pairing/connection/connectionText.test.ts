import { expect, test } from 'vitest';
import type { LineEvent, LoggedCall } from '../../mac/callLog';
import { connectionText } from './connectionText';

const now = Date.parse('2026-12-25T12:00:00Z');
const call = (fields: Partial<LoggedCall> = {}): LineEvent => ({
  kind: 'call',
  at: now - 1000,
  method: 'sessions',
  ms: 40,
  path: 'lan',
  outcome: 'answered',
  ...fields,
});
const timeout = call({ at: now - 190_000, ms: 10_000, outcome: 'timeout' });
const text = (path: 'lan' | 'relay' | 'tailscale', events: LineEvent[]) =>
  connectionText('Studio', path, events, now);

test('a quiet line says what its path means', () => {
  expect(text('lan', [call()]).text).toMatch(/^Your phone reaches Studio on your own network/);
  expect(text('tailscale', []).text).toMatch(/directly, over Tailscale\.$/);
  expect(text('relay', [call()]).text).toMatch(/calls go through Mesa's relay and take longer\.$/);
});

test('a timeout or a redial is said with its reason until the Mac answers, then as reconnected', () => {
  const redial: LineEvent = { kind: 'redial', at: now - 5000, lost: 'relay', times: 2 };
  expect(text('relay', [timeout, call()])).toEqual({
    trouble: true,
    text: 'Studio is not answering: a call got no answer in 10 s (3m ago).',
  });
  expect(text('relay', [redial, timeout])).toEqual({
    trouble: true,
    text: 'The connection to the relay closed (just now), so your phone opens a new one to Studio.',
  });
  expect(text('relay', [{ ...redial, lost: 'direct' }]).text).toBe(
    "The direct connection to Studio closed (just now), so calls go through Mesa's relay.",
  );
  expect(text('lan', [call({ outcome: 'failed' }), timeout])).toEqual({
    trouble: false,
    text: 'Reconnected to Studio after a dead line: a call got no answer in 10 s (3m ago).',
  });
});

test('a call that timed out while the Mac answered another is no dead line', () => {
  const slow = call({ method: 'prs', at: now - 95_000, ms: 90_000, outcome: 'timeout' });
  const meanwhile = call({ at: now - 30_000 });
  expect(text('lan', [slow, meanwhile])).toEqual(text('lan', [meanwhile]));
});
