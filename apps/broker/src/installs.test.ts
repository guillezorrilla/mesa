import { expect, test } from 'vitest';
import { handle } from './broker.js';
import { BROKER, ENV, sqliteD1, vendor } from './broker-harness.js';
import type { InstallsDeps } from './installs.js';
import { d1Installs } from './installs-d1.js';
import type { Limit } from './limit.js';

const ID = '3f6c2a9e-8b1d-4e7a-9c20-5d4b3a2f1e0c';
const OTHER = 'a1b2c3d4-e5f6-4a7b-8c9d-0e1f2a3b4c5d';

async function installsBroker(day = '2026-10-14T23:50:00.000Z', limit: Limit = async () => true) {
  const { d1, rows } = await sqliteD1();
  let now = new Date(day);
  const installs: InstallsDeps = { store: d1Installs(d1), limit, now: () => now };
  const send = (method: string, path: string, body?: unknown) =>
    handle(
      new Request(`${BROKER}${path}`, {
        method,
        ...(body === undefined ? {} : { body: JSON.stringify(body) }),
        headers: { 'cf-connecting-ip': '203.0.113.7' },
      }),
      ENV,
      vendor().upstream,
      { installs },
    );
  return { send, rows, later: (at: string) => (now = new Date(at)) };
}

test('an install ping keeps the install and each version it reached, by UTC day', async () => {
  const { send, rows, later } = await installsBroker();
  const ping = (version: string) =>
    send('POST', '/installs', { id: ID, version, channel: 'stable' });
  expect((await ping('0.3.3')).status).toBe(204);
  later('2026-10-15T08:00:00.000Z');
  await ping('0.3.3');
  later('2026-10-20T08:00:00.000Z');
  const answer = await ping('0.3.4');
  expect([answer.status, await answer.text()]).toEqual([204, '']);
  expect(rows('installs')).toEqual([
    {
      id: ID,
      first_seen: '2026-10-14',
      last_seen: '2026-10-20',
      version: '0.3.4',
      channel: 'stable',
    },
  ]);
  expect(rows('install_versions')).toEqual([
    { id: ID, version: '0.3.3', first_seen: '2026-10-14' },
    { id: ID, version: '0.3.4', first_seen: '2026-10-20' },
  ]);
});

test.each([
  ['an id that is not a UUID', { id: 'mesa-1', version: '0.3.3', channel: 'stable' }],
  ['an empty version', { id: ID, version: '', channel: 'stable' }],
  ['a version over 40 characters', { id: ID, version: 'v'.repeat(41), channel: 'stable' }],
  ['a version of only spaces', { id: ID, version: '  ', channel: 'stable' }],
  ['another channel', { id: ID, version: '0.3.3', channel: 'nightly' }],
  ['no body', undefined],
])('an install ping with %s is 400 and keeps nothing', async (_, body) => {
  const { send, rows } = await installsBroker();
  expect((await send('POST', '/installs', body)).status).toBe(400);
  expect([rows('installs'), rows('install_versions')]).toEqual([[], []]);
});

test('erasing an install removes only its rows; a malformed id is 400', async () => {
  const { send, rows } = await installsBroker();
  for (const id of [ID, OTHER])
    await send('POST', '/installs', { id, version: '0.3.3', channel: 'beta' });
  expect((await send('DELETE', `/installs/${ID}`)).status).toBe(204);
  expect(rows('installs').map((row) => row.id)).toEqual([OTHER]);
  expect(rows('install_versions').map((row) => row.id)).toEqual([OTHER]);
  expect((await send('DELETE', '/installs/mesa-1')).status).toBe(400);
  expect((await send('GET', '/installs')).status).toBe(404);
});

test('both install routes past the limit for their IP are 429; without D1 they are 503', async () => {
  const keys: string[] = [];
  const { send, rows } = await installsBroker(undefined, async (key) => {
    keys.push(key);
    return false;
  });
  const ping = { id: ID, version: '0.3.3', channel: 'stable' };
  expect((await send('POST', '/installs', ping)).status).toBe(429);
  expect((await send('DELETE', `/installs/${ID}`)).status).toBe(429);
  expect(keys).toEqual(['203.0.113.7', '203.0.113.7']);
  expect(rows('installs')).toEqual([]);
  for (const [method, path, body] of [
    ['POST', '/installs', JSON.stringify(ping)],
    ['DELETE', `/installs/${ID}`, undefined],
  ] as const) {
    const bare = await handle(
      new Request(`${BROKER}${path}`, { method, ...(body ? { body } : {}) }),
      ENV,
      vendor().upstream,
    );
    expect([bare.status, await bare.json()]).toEqual([503, { error: 'not_configured' }]);
  }
});

test('an uppercase install ID is kept lowercase, and a store failure is 500, not a crash', async () => {
  const { send, rows } = await installsBroker();
  await send('POST', '/installs', { id: ID.toUpperCase(), version: '0.3.3', channel: 'stable' });
  expect(rows('installs').map((row) => row.id)).toEqual([ID]);
  expect((await send('DELETE', `/installs/${ID.toUpperCase()}`)).status).toBe(204);
  expect(rows('installs')).toEqual([]);
  const failing = await handle(
    new Request(`${BROKER}/installs`, {
      method: 'POST',
      body: JSON.stringify({ id: ID, version: '0.3.3', channel: 'stable' }),
    }),
    ENV,
    vendor().upstream,
    {
      installs: {
        store: { save: () => Promise.reject(new Error('D1 down')), remove: async () => {} },
        limit: async () => true,
        now: () => new Date(),
      },
    },
  );
  expect([failing.status, await failing.json()]).toEqual([500, { error: 'store_failed' }]);
});
