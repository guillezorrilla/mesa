import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import * as phone from '@mesa/core/phone';
import { tempDir } from '@mesa/core/testing';
import { afterEach, expect, test, vi } from 'vitest';
import { measure } from './reply-latency.mjs';

const broker = 'https://broker.example.test';
const tap = 'http://127.0.0.1:4817';
const row = {
  id: 'a',
  title: 'Tide',
  project: null,
  state: 'idle',
  since: '',
  context: null,
  unread: false,
};
type Message = Parameters<typeof phone.sealMessage>[3];
type Deliver = (message: Message) => void;

function fixture() {
  vi.useFakeTimers();
  const log = vi.spyOn(console, 'log').mockImplementation(() => {});
  const dir = tempDir();
  const env = { MEASURE_DIR: dir, MESA_PROFILE: 'tide', LABEL: 'test' };
  const read = (name: string) => JSON.parse(readFileSync(join(dir, name), 'utf8'));
  const save = (name: string, data: object) => writeFileSync(join(dir, name), JSON.stringify(data));
  const link = {
    broker: tap,
    pairingId: 'pairing-0123456789',
    macKey: phone.newKeyPair().publicKey,
    secret: phone.newSecret(),
  };
  save('seed.json', { short: { id: 'a' }, long: { id: 'b' } });
  save('pairing.json', {
    broker,
    pairingId: link.pairingId,
    macKey: link.macKey,
    privateKey: phone.newKeyPair().privateKey,
    phoneToken: 'invented',
    sentSeq: 1,
    takenSeq: 0,
  });

  // The real phone line on in-memory sockets. The fake Mac can answer via either path.
  function client(
    handle: (
      call: phone.PhoneCall,
      reply: (result: unknown, via?: Deliver) => void,
      relay: Deliver,
    ) => void,
  ) {
    const keys = phone.phoneKeys(read('pairing.json'));
    const mac = { ...keys, seal: keys.open, open: keys.seal };
    let relay: Deliver;
    let seq = 0;
    const webSocketConnect: typeof phone.webSocketConnect = (url, on) => {
      const deliver: Deliver = (message) => {
        const box = phone.sealMessage(mac, ++seq, new Date(), message);
        on.message(JSON.stringify({ t: 'msg', box, id: seq }));
      };
      if (url.startsWith('wss://')) relay = deliver;
      setTimeout(on.open, 1);
      return {
        close: vi.fn(),
        send(data) {
          const { t, box } = JSON.parse(data);
          if (t === 'auth') on.message('{"t":"ready"}');
          if (t !== 'send') return;
          const got = phone.openMessage(mac, box, 0);
          if (typeof got === 'string') throw new Error(got);
          if (got.message.kind !== 'request') return;
          const { id, call } = got.message;
          handle(call, (result, via = deliver) => via({ kind: 'response', id, result }), relay);
        },
      };
    };
    return { ...phone, webSocketConnect };
  }
  return {
    env,
    read,
    save,
    client,
    link: phone.formatPairingLink(link),
    summaries: () => log.mock.calls.map(([text]) => JSON.parse(text)),
  };
}

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

test('a push setup timeout preserves earlier RPCs, their actual paths and separate summaries', async () => {
  const { env, read, client, summaries } = fixture();
  let lists = 0;
  const p = client((call, reply, relay) => {
    if (call.method === 'watch') return;
    lists++;
    const result = { rows: [] };
    if (lists === 1) {
      relay({ kind: 'direct', hosts: ['192.168.1.5'], port: 1234 });
      // Discovery completes before this relay answer, but the call never used the LAN.
      setTimeout(() => reply(result), 5);
    } else if (lists === 4) reply(result, relay);
    else if (lists !== 5) reply(result); // A direct timeout drops later calls back to relay.
  });
  const run = measure(p, { ...env, OPENS: '1', TRIALS: '4' }, ['open', 'calls', 'push'], vi.fn());
  const failure = expect(run).rejects.toThrow('did not answer');
  await vi.runAllTimersAsync();
  await failure;
  const record = read('phone-direct-test.json');
  expect(record.aborted).toEqual({ mode: 'push', operation: 'watch', error: 'timeout' });
  expect(record.path).toBe('mixed');
  expect(record.results['open to sessions'][0].path).toBe('relay');
  expect(record.results['open to first direct call'][0].path).toBe('lan');
  const calls = record.results['calls in a row'];
  expect(calls).toMatchObject([
    { path: 'lan' },
    { path: 'mixed' },
    { path: 'lan', error: 'timeout' },
    { path: 'relay' },
  ]);
  expect(record.frames.filter((f: { rpcId: string }) => f.rpcId === calls[1].rpcId)).toMatchObject([
    { path: 'lan' },
    { path: 'relay' },
  ]);
  expect(JSON.stringify(record)).not.toMatch(/"box"|invented/);
  expect(summaries().filter((s) => s.name === 'calls in a row')).toMatchObject([
    { path: 'lan', n: 2, failed: 1 },
    { path: 'mixed', n: 1 },
    { path: 'relay', n: 1 },
  ]);
});

test('relay run bypasses the tap, validates controls, refreshes Inbox and marks unverified retries', async () => {
  const { env, read, save, client, link, summaries } = fixture();
  const http = vi.fn(async () => new Response('{}', { status: 201 }));
  await expect(measure(phone, env, ['join', link], http)).rejects.toThrow('MEASURE_BROKER');
  await expect(
    measure(phone, { ...env, MEASURE_BROKER: tap }, ['join', link], http),
  ).rejects.toThrow('MEASURE_BROKER');
  save('pairing.json', { broker: tap });
  await expect(measure(phone, env, ['http'], http)).rejects.toThrow('MEASURE_BROKER');
  expect(http).not.toHaveBeenCalled();
  http.mockResolvedValueOnce(Response.json({ phoneToken: 'invented' }, { status: 201 }));
  await measure(phone, { ...env, MEASURE_BROKER: broker }, ['join', link], http);
  expect(read('pairing.json').broker).toBe(broker);
  await expect(measure(phone, env, ['dead'], http)).rejects.toThrow('MEASURE_PATH=relay');
  await expect(measure(phone, { ...env, MEASURE_PATH: 'away' }, ['dead'], http)).rejects.toThrow(
    'MEASURE_PATH=relay',
  );

  const statuses = [200, 200, 401, 200, 502, 302, 401, 401, 200, 200, 200, 404];
  http.mockImplementation(async () => new Response(null, { status: statuses.shift() }));
  let inbox = 0;
  let mark = '';
  let retries = 0;
  const p = client((call, reply, relay) => {
    if (call.method === 'sessions') {
      if (mark && ++retries === 1) return;
      reply({ rows: [] });
    } else if (call.method === 'inbox') {
      inbox++;
      reply({ notices: [] });
    } else if (call.method === 'gates') reply({ gates: [] });
    else if (call.method === 'watch') {
      for (const state of ['working', 'queued', 'idle'])
        relay({ kind: 'update', rows: [{ ...row, state }], order: [], gone: [] });
      reply({});
    } else if (call.method === 'session') reply({ row, goal: null, replies: [], tail: [] });
    else if (call.method === 'send') {
      expect(call.text).toMatch(/^dead mark-[a-f0-9-]{36} short$/);
      mark = call.text.split(' ')[1];
      reply({ status: 'sent' });
    }
  });
  const run = measure(
    p,
    { ...env, MEASURE_PATH: 'relay', MINUTES: '1.1', ROUNDS: '2' },
    ['http', 'watch', 'dead'],
    http,
  );
  await vi.runAllTimersAsync();
  await run;
  const { results } = read('phone-relay-test.json');
  expect(results['http, edge only'][0].error).toContain('502');
  expect(results['http, Worker only'][0].error).toContain('302');
  expect(results['http, object, reads only'][0].error).toBeUndefined();
  expect(results['http, object, reads only'][1].error).toContain('expected 401');
  expect(results['http, object, one write'][0].error).toContain('401');
  expect(summaries().find((s) => s.name === 'http, object, one write')).not.toHaveProperty(
    'median',
  );
  expect(inbox).toBe(4); // Each minute and each idle update.
  expect(mark).toBeTruthy();
  expect(results['after a dead socket']).toMatchObject([
    { mark, verified: false, error: 'timeout', path: 'relay' },
    { mark, verified: false, path: 'relay' },
  ]);
  expect(summaries().at(-1)).toMatchObject({
    status: expect.stringContaining('unverified'),
    failed: 1,
  });
});
