import { MacCallError } from '@mesa/core/phone';
import { expect, test } from 'vitest';
import { callLog } from './callLog';

/** A log over a clock the test moves. */
function log() {
  let clock = 0;
  const calls = callLog(() => clock);
  const call = (method: string, ms: number, error?: Error) =>
    calls
      .timed(
        method,
        () => 'lan',
        async () => {
          clock += ms;
          if (error) throw error;
        },
      )
      .catch(() => undefined);
  return { calls, call };
}

test('each call is logged with its time, path and outcome, newest first, and none of its words', async () => {
  const { calls, call } = log();
  await call('sessions', 40);
  await call('inbox', 10_000, new MacCallError('timeout', 'the Mac did not answer in time'));
  await call('file', 5, new MacCallError('failed', 'no file private/plan.md'));
  expect(calls.events()).toEqual([
    { kind: 'call', at: 10_040, method: 'file', ms: 5, path: 'lan', outcome: 'failed' },
    { kind: 'call', at: 40, method: 'inbox', ms: 10_000, path: 'lan', outcome: 'timeout' },
    { kind: 'call', at: 0, method: 'sessions', ms: 40, path: 'lan', outcome: 'answered' },
  ]);
});

test('the newest 20 calls stay, and a redial leaves with the calls before it', async () => {
  const { calls, call } = log();
  await call('first', 1);
  calls.redialed('relay');
  for (let i = 0; i < 20; i += 1) await call(`call-${i}`, 1);
  expect(calls.events()).toHaveLength(20);
  expect(calls.events().at(-1)).toMatchObject({ method: 'call-0' });
});

test('redials in a row are one entry, and tell who listens', () => {
  const { calls } = log();
  let told = 0;
  calls.subscribe(() => {
    told += 1;
  });
  calls.redialed('relay');
  calls.redialed('relay');
  calls.redialed('direct');
  expect(told).toBe(3);
  expect(calls.events()).toEqual([
    { kind: 'redial', at: 0, lost: 'direct', times: 1 },
    { kind: 'redial', at: 0, lost: 'relay', times: 2 },
  ]);
});

test('a call waiting when the phone hung up is not logged', async () => {
  const { calls } = log();
  await calls.timed(
    'sessions',
    () => 'relay',
    async () => calls.paused(),
  );
  expect(calls.events()).toEqual([]);
});
