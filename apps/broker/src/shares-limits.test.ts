import { expect, test } from 'vitest';
import { get, post, sealed, sharesBroker, vendor } from './broker-harness.js';
import type { D1 } from './installs-d1.js';
import type { Limit } from './limit.js';
import { d1Shares } from './shares-d1.js';
import {
  ADDRESS_DAY,
  EVERYONE_DAY,
  HELD_MAX_CHARS,
  SHARE_MAX_BYTES,
  shareLimits,
} from './shares-limits.js';

test('a share over the size cap is 413, whether or not it says its size; bad days are 400', async () => {
  const { create, send, db } = await sharesBroker();
  expect((await create(sealed(SHARE_MAX_BYTES))).status).toBe(201);
  expect((await create(sealed(SHARE_MAX_BYTES + 1))).status).toBe(413);
  let pulled = 0;
  const endless = new ReadableStream({
    pull: (controller) => {
      pulled += 1;
      controller.enqueue(new Uint8Array(100_000));
    },
  });
  const unread = await sharesBroker({}, { store: d1Shares({} as D1) });
  const streamed = await unread.send('POST', '/shares', { body: endless });
  expect([streamed.status, pulled < 15]).toEqual([413, true]);
  for (const days of ['0', '31', '-1', '1.5', 'x', ''])
    expect((await create(sealed(), `/shares?days=${days}`)).status).toBe(400);
  expect((await create('short')).status).toBe(400);
  expect((await send('GET', '/shares/not-an-id')).status).toBe(404);
  expect(db.prepare('SELECT COUNT(*) AS n FROM shares').get().n).toBe(1);
});

test("an address's daily cap holds, an update counts, and another address or day goes on", async () => {
  const { create, send, clock } = await sharesBroker();
  const first = await create();
  for (let i = 2; i < ADDRESS_DAY.uploads; i += 1) expect((await create()).status).toBe(201);
  const path = `/shares/${first.id}`;
  const update = { body: sealed(), token: first.ownerToken };
  expect((await send('PUT', path, update)).status).toBe(200);
  const refused = await create();
  expect(refused.status).toBe(429);
  expect(await refused.answer.json()).toEqual({
    error: 'daily_limit',
    scope: 'address',
    resetsAt: '2026-12-22T00:00:00.000Z',
  });
  expect(refused.answer.headers.get('retry-after')).toBe(String(14 * 3600));
  expect((await send('PUT', path, update)).status).toBe(429);
  expect((await create(sealed(), '/shares', '203.0.113.8')).status).toBe(201);
  clock.now = new Date('2026-12-22T00:00:00.000Z');
  expect((await create()).status).toBe(201);
});

test('an IPv6 /64 is one address, however it is written', async () => {
  const { create } = await sharesBroker();
  const ips = ['2001:db8:0:1::1', '2001:DB8::1:a:b:c:d', '2001:0db8:0000:0001:ffff::9'];
  for (let i = 0; i < ADDRESS_DAY.uploads; i += 1)
    expect((await create(sealed(), '/shares', ips[i % 3])).status).toBe(201);
  expect((await create(sealed(), '/shares', '2001:db8:0:1:5::')).status).toBe(429);
  expect((await create(sealed(), '/shares', '2001:db8:0:2::1')).status).toBe(201);
});

test("bytes count against an address's day, everyone's day and what is held, each with its reset", async () => {
  const { create, send, db, held } = await sharesBroker();
  const big = sealed(SHARE_MAX_BYTES);
  // 666,667 characters each: 14 fit an address's 10 million.
  for (let i = 0; i < 14; i += 1) expect((await create(big)).status).toBe(201);
  expect(await create(big)).toMatchObject({ status: 429, scope: 'address' });
  const count = (uploads: number, chars: number) =>
    db
      .prepare("UPDATE share_uploads SET uploads = ?, chars = ? WHERE who = ''")
      .run(uploads, chars);
  const other = '198.51.100.9';
  count(EVERYONE_DAY.uploads, 0);
  expect(await create(sealed(), '/shares', other)).toMatchObject({
    status: 429,
    error: 'daily_limit',
    scope: 'everyone',
    resetsAt: '2026-12-22T00:00:00.000Z',
  });
  count(0, EVERYONE_DAY.chars - 53);
  expect(await create(sealed(), '/shares', other)).toMatchObject({
    status: 429,
    scope: 'everyone',
  });
  count(0, 0);
  const mine = await create(sealed(), '/shares', other);
  db.prepare('UPDATE shares_held SET chars = ?').run(HELD_MAX_CHARS);
  // Full: room comes with the first sweep after the first expiry. A replacement of the same size fits.
  expect(await create(sealed(), '/shares', other)).toMatchObject({
    status: 429,
    error: 'store_full',
    resetsAt: '2026-12-29T00:05:00.000Z',
  });
  const put = { body: sealed(), token: mine.ownerToken, ip: other };
  expect((await send('PUT', `/shares/${mine.id}`, put)).status).toBe(200);
  expect((await send('PUT', `/shares/${mine.id}`, { ...put, body: sealed(41) })).status).toBe(429);
  expect(held()).toBe(HELD_MAX_CHARS);
});

test('past a minute limit is 429; without the database or the address key nothing is kept', async () => {
  const no: Limit = async () => false;
  const limited = await sharesBroker({}, { uploads: no, views: no });
  const upload = await limited.create();
  expect(upload).toMatchObject({
    status: 429,
    error: 'rate_limited',
    resetsAt: '2026-12-21T10:01:00.000Z',
  });
  expect((await limited.send('GET', `/shares/${'a'.repeat(22)}`)).status).toBe(429);
  const keyless = await sharesBroker({ SHARES_ADDRESS_KEY: undefined });
  expect(await keyless.create()).toMatchObject({ status: 503, error: 'not_configured' });
  const adminless = await sharesBroker({ SHARES_ADMIN_TOKEN: undefined });
  expect((await adminless.send('GET', '/shares', { token: 'undefined' })).status).toBe(503);
  expect((await post('/shares', {}, vendor().upstream)).status).toBe(503);
  expect((await get(`/shares/${'a'.repeat(22)}`)).status).toBe(503);
});

test('without limits of its own a broker has those of today, written out here', async () => {
  expect(shareLimits({})).toEqual({
    maxBytes: 500_000,
    address: { uploads: 20, chars: 10_000_000 },
    everyone: { uploads: 1000, chars: 40_000_000 },
    heldChars: 400_000_000,
  });
});

test("a broker's own limits hold, larger or smaller", async () => {
  const large = await sharesBroker({ SHARE_MAX_KB: '1400' });
  expect((await large.create(sealed(1_400_000))).status).toBe(201);
  const over = await large.create(sealed(1_400_001));
  expect([over.status, await over.answer.json()]).toEqual([
    413,
    { error: 'too_large', maxBytes: 1_400_000 },
  ]);
  const few = await sharesBroker({
    SHARE_ADDRESS_DAY_UPLOADS: '1',
    SHARE_EVERYONE_DAY_UPLOADS: '2',
  });
  expect((await few.create()).status).toBe(201);
  expect(await few.create()).toMatchObject({ status: 429, scope: 'address' });
  expect((await few.create(sealed(), '/shares', '198.51.100.9')).status).toBe(201);
  expect(await few.create(sealed(), '/shares', '198.51.100.10')).toMatchObject({
    status: 429,
    scope: 'everyone',
  });
  const mb = sealed(750_000);
  const sizes = { SHARE_MAX_KB: '750' };
  for (const [name, said] of [
    ['SHARE_ADDRESS_DAY_MB', { error: 'daily_limit', scope: 'address' }],
    ['SHARE_EVERYONE_DAY_MB', { error: 'daily_limit', scope: 'everyone' }],
    ['SHARE_HELD_MB', { error: 'store_full' }],
  ] as const) {
    const { create } = await sharesBroker({ ...sizes, [name]: '1' });
    expect((await create(mb)).status).toBe(201);
    expect(await create()).toMatchObject({ status: 429, ...said });
  }
});

test.each([
  ['SHARE_MAX_KB', '1401', 1400],
  ['SHARE_HELD_MB', '9001', 9000],
  ['SHARE_ADDRESS_DAY_UPLOADS', '0', 1_000_000],
  ['SHARE_ADDRESS_DAY_MB', 'ten', 9000],
  ['SHARE_EVERYONE_DAY_UPLOADS', '', 1_000_000],
  ['SHARE_EVERYONE_DAY_MB', '1.5', 9000],
])('a broker with %s = "%s" does nothing but say so', async (name, value, most) => {
  const { send, db } = await sharesBroker({ [name]: value });
  const reason = `${name} must be a whole number from 1 to ${most}`;
  for (const [method, path] of [
    ['GET', '/about'],
    ['POST', '/shares'],
    ['GET', '/authorize/github?state=n1.49152'],
  ] as const) {
    const answer = await send(method, path);
    expect([answer.status, await answer.json()]).toEqual([500, { error: 'bad_limits', reason }]);
  }
  expect(db.prepare('SELECT COUNT(*) AS n FROM shares').get().n).toBe(0);
});
