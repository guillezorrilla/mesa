// Sealed shares (ADR-0041): kept for whoever has the link, inside caps no installation ID passes.
import { afterEach, expect, test, vi } from 'vitest';
import type { Env } from '../broker.js';
import { consoleSpies, sealed, sharesBroker } from '../broker-harness.js';

afterEach(() => vi.restoreAllMocks());

test('a share is kept under a random id and served to anyone as the bytes that were sent', async () => {
  const { create, send, db } = await sharesBroker();
  const bytes = crypto.getRandomValues(new Uint8Array(1000));
  const made = await create(bytes);
  expect(made.status).toBe(201);
  expect(made.id).toMatch(/^[\w-]{22}$/);
  expect(made.ownerToken).toMatch(/^[\w-]{43}$/);
  expect(made.expiresAt).toBe('2026-12-28T10:00:00.000Z');
  expect((await create(bytes)).id).not.toBe(made.id);
  const read = await send('GET', `/shares/${made.id}`, {
    ip: '198.51.100.4',
    origin: 'https://mesaai.dev',
  });
  expect(read.status).toBe(200);
  expect(new Uint8Array(await read.arrayBuffer())).toEqual(bytes);
  expect(Object.fromEntries(read.headers)).toEqual({
    'access-control-allow-origin': 'https://mesaai.dev',
    'access-control-expose-headers': 'x-share-expires',
    'cache-control': 'no-store',
    'content-disposition': 'attachment; filename="mesa-share.bin"',
    'content-type': 'application/octet-stream',
    'cross-origin-resource-policy': 'same-origin',
    vary: 'origin',
    'x-content-type-options': 'nosniff',
    'x-share-expires': '2026-12-28T10:00:00.000Z',
  });
  // Neither the token nor the address is kept, only what they hash to.
  const kept = JSON.stringify([
    db.prepare('SELECT * FROM shares').all(),
    db.prepare('SELECT * FROM share_uploads').all(),
  ]);
  expect(kept).not.toContain(made.ownerToken);
  expect(kept).not.toContain('203.0.113.7');
});

test("the page at either of the site's addresses reads a share, and no other page does", async () => {
  const { create, send } = await sharesBroker();
  const { id } = await create();
  const allowed = async (origin?: string, env?: Env) => {
    const answer = await send('GET', `/shares/${id}`, { origin, env });
    expect(answer.headers.get('vary')).toBe('origin');
    return answer.headers.get('access-control-allow-origin');
  };
  for (const site of ['https://mesaai.dev', 'https://mesa-hq.pages.dev'])
    expect(await allowed(site)).toBe(site);
  for (const other of [
    undefined,
    'null',
    'http://mesaai.dev',
    'https://mesaai.dev:8443',
    'https://www.mesaai.dev',
    'https://mesaai.dev.evil.example',
    'https://evil-mesaai.dev',
    'https://x.mesa-hq.pages.dev',
  ])
    expect(await allowed(other), other).toBeNull();
  // A broker of one's own names its one page.
  const mine = { SHARE_VIEWER_ORIGIN: 'http://localhost:8788' };
  expect(await allowed('http://localhost:8788', mine)).toBe('http://localhost:8788');
  expect(await allowed('https://mesaai.dev', mine)).toBeNull();
});

test('only the owner token replaces or removes a share, and a replaced one keeps its id', async () => {
  const { create, send, clock, held } = await sharesBroker();
  const { id, ownerToken: token } = await create();
  const path = `/shares/${id}`;
  const next = sealed(80, 9);
  for (const wrong of [undefined, 'nope']) {
    expect((await send('PUT', path, { body: next, token: wrong })).status).toBe(401);
    expect((await send('DELETE', path, { token: wrong })).status).toBe(401);
  }
  clock.now = new Date('2026-12-23T10:00:00.000Z');
  const put = await send('PUT', `${path}?days=30`, { body: next, token });
  expect([put.status, await put.json()]).toEqual([
    200,
    { id, expiresAt: '2027-01-22T10:00:00.000Z' },
  ]);
  expect(new Uint8Array(await (await send('GET', path)).arrayBuffer())).toEqual(next);
  expect(held()).toBe(107);
  const missing = `/shares/${'a'.repeat(22)}`;
  expect((await send('PUT', missing, { body: next, token })).status).toBe(404);
  expect((await send('DELETE', missing, { token })).status).toBe(404);
  expect((await send('DELETE', path, { token })).status).toBe(204);
  expect((await send('GET', path)).status).toBe(404);
  expect(held()).toBe(0);
});

test('an expired share is 404 for everyone at once, and the sweep deletes it', async () => {
  const { create, send, clock, store, db, held } = await sharesBroker();
  const short = await create(sealed(), '/shares?days=1');
  const long = await create(sealed(), '/shares?days=30');
  clock.now = new Date('2026-12-22T09:59:00.000Z');
  const last = await send('GET', `/shares/${short.id}`);
  expect(last.status).toBe(200);
  clock.now = new Date('2026-12-22T10:00:00.000Z');
  expect((await send('GET', `/shares/${short.id}`)).status).toBe(404);
  const revive = { body: sealed(), token: short.ownerToken };
  expect((await send('PUT', `/shares/${short.id}`, revive)).status).toBe(404);
  db.exec('UPDATE shares_held SET chars = 999');
  await store.sweep(clock.now.getTime());
  expect(db.prepare('SELECT id FROM shares').all()).toEqual([{ id: long.id }]);
  expect(db.prepare('SELECT * FROM share_uploads').all()).toEqual([]);
  expect(held()).toBe(54);
});

test('SHARING=off refuses uploads and views before D1, and still removes', async () => {
  const on = await sharesBroker();
  const { id, ownerToken: token } = await on.create();
  const assertNever = (): never => {
    throw new Error('reached');
  };
  const { send } = await sharesBroker(
    { SHARING: 'off' },
    { store: { ...on.store, read: assertNever, write: assertNever }, uploads: assertNever },
  );
  const body = sealed();
  for (const answer of [
    await send('POST', '/shares', { body, token }),
    await send('PUT', `/shares/${id}`, { body, token }),
    await send('GET', `/shares/${id}`, { token }),
  ])
    expect([answer.status, await answer.json()]).toEqual([503, { error: 'sharing_off' }]);
  expect((await send('DELETE', `/shares/${id}`, { token })).status).toBe(204);
});

test('the owner reads how much is held and nothing of what', async () => {
  const { create, send } = await sharesBroker();
  await create();
  await create(sealed(60));
  const read = await send('GET', '/shares', { token: 'admin-1' });
  expect([read.status, await read.json()]).toEqual([200, { shares: 2, bytes: 100 }]);
  expect((await send('GET', '/shares')).status).toBe(401);
  expect((await send('GET', '/shares', { token: 'admin-2' })).status).toBe(401);
});

test('no console call is made while a share is kept, read and removed', async () => {
  const spies = consoleSpies();
  const { create, send } = await sharesBroker();
  const { id, ownerToken: token } = await create();
  await send('GET', `/shares/${id}`);
  await send('DELETE', `/shares/${id}`, { token });
  for (const spy of spies) expect(spy).not.toHaveBeenCalled();
});
