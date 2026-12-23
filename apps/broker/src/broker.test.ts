import { afterEach, expect, test, vi } from 'vitest';
import { apnsPusher } from './apns.js';
import { type Env, handle, type Upstream } from './broker.js';
import type { InstallsDeps } from './installs.js';
import { type D1, d1Installs } from './installs-d1.js';
import type { Limit } from './limit.js';
import { paired } from './pairing-harness.js';
import type { SharesDeps } from './shares.js';
import { d1Shares } from './shares-d1.js';
import {
  ADDRESS_DAY,
  EVERYONE_DAY,
  HELD_MAX_CHARS,
  SHARE_MAX_BYTES,
  shareLimits,
} from './shares-limits.js';

const ENV: Env = {
  ATLASSIAN_CLIENT_ID: 'client-1',
  ATLASSIAN_CLIENT_SECRET: 'secret-1',
  NOTION_CLIENT_ID: 'notion-client',
  NOTION_CLIENT_SECRET: 'notion-secret',
  CLICKUP_CLIENT_ID: 'clickup-client',
  CLICKUP_CLIENT_SECRET: 'clickup-secret',
  LINEAR_CLIENT_ID: 'linear-client',
  LINEAR_CLIENT_SECRET: 'linear-secret',
  GITHUB_CLIENT_ID: 'github-client',
  GITHUB_CLIENT_SECRET: 'github-secret',
};
const BROKER = 'https://broker.example.test';

/**
 * A vendor token endpoint that records each request (its body read as JSON, or as a form when sent
 * as one) and answers `status` with `body`.
 */
function vendor(status = 200, body: unknown = { access_token: 'at-1', refresh_token: 'rt-1' }) {
  const calls: { url: string; body: unknown; authorization?: string | null; form?: true }[] = [];
  const upstream: Upstream = async (url, init) => {
    const headers = new Headers(init.headers);
    const authorization = headers.get('authorization');
    const form = headers.get('content-type') === 'application/x-www-form-urlencoded';
    calls.push({
      url,
      body: form
        ? Object.fromEntries(new URLSearchParams(String(init.body)))
        : JSON.parse(String(init.body)),
      ...(authorization ? { authorization } : {}),
      ...(form ? { form } : {}),
    });
    return new Response(JSON.stringify(body), { status });
  };
  return { upstream, calls };
}

const get = (path: string, env = ENV) =>
  handle(new Request(`${BROKER}${path}`), env, vendor().upstream);
const post = (path: string, body: unknown, upstream: Upstream, env = ENV) =>
  handle(
    new Request(`${BROKER}${path}`, { method: 'POST', body: JSON.stringify(body) }),
    env,
    upstream,
  );

test('authorize sends the browser to Atlassian with the client id, scopes, callback, and state', async () => {
  const answer = await get('/authorize/atlassian?state=n1.49152');
  expect(answer.status).toBe(302);
  const to = new URL(answer.headers.get('location') ?? '');
  expect(`${to.origin}${to.pathname}`).toBe('https://auth.atlassian.com/authorize');
  expect(Object.fromEntries(to.searchParams)).toEqual({
    client_id: 'client-1',
    scope:
      'read:jira-work write:jira-work read:jira-user read:board-scope:jira-software read:sprint:jira-software read:project:jira read:page:confluence read:space:confluence read:hierarchical-content:confluence search:confluence read:me offline_access',
    redirect_uri: `${BROKER}/callback/atlassian`,
    state: 'n1.49152',
    audience: 'api.atlassian.com',
    response_type: 'code',
    prompt: 'consent',
  });
  expect((await get('/authorize/atlassian')).status).toBe(400);
});

test('the callback relays the code or the error, with the state, to the loopback port', async () => {
  const code = await get('/callback/atlassian?code=c1&state=n1.49152');
  expect(code.status).toBe(302);
  expect(code.headers.get('location')).toBe(
    'http://127.0.0.1:49152/callback?code=c1&state=n1.49152',
  );
  const denied = await get('/callback/atlassian?error=access_denied&state=n1.50000');
  expect(denied.headers.get('location')).toBe(
    'http://127.0.0.1:50000/callback?error=access_denied&state=n1.50000',
  );
});

test.each(['n1', 'n1.', 'n1.80', 'n1.1023', 'n1.65536', 'n1.4915x', 'n1.-2000'])(
  'the callback refuses a state naming no loopback port: %s',
  async (state) => {
    const answer = await get(`/callback/atlassian?code=c1&state=${state}`);
    expect(answer.status).toBe(400);
    expect(answer.headers.get('location')).toBeNull();
  },
);

test('a code exchanges with the client secret and the same callback, the answer passed through', async () => {
  const { upstream, calls } = vendor(200, { access_token: 'at-1', expires_in: 3600 });
  const answer = await post(
    '/token/atlassian',
    { grant_type: 'authorization_code', code: 'c1' },
    upstream,
  );
  expect(calls).toEqual([
    {
      url: 'https://auth.atlassian.com/oauth/token',
      body: {
        grant_type: 'authorization_code',
        code: 'c1',
        client_id: 'client-1',
        client_secret: 'secret-1',
        redirect_uri: `${BROKER}/callback/atlassian`,
      },
    },
  ]);
  expect(answer.status).toBe(200);
  expect(await answer.json()).toEqual({ access_token: 'at-1', expires_in: 3600 });
});

test("a refresh sends the refresh token, and the vendor's refusal comes back unchanged", async () => {
  const { upstream, calls } = vendor(403, { error: 'invalid_grant' });
  const answer = await post(
    '/token/atlassian',
    { grant_type: 'refresh_token', refresh_token: 'rt-1' },
    upstream,
  );
  expect(calls[0]?.body).toEqual({
    grant_type: 'refresh_token',
    refresh_token: 'rt-1',
    client_id: 'client-1',
    client_secret: 'secret-1',
  });
  expect(answer.status).toBe(403);
  expect(await answer.json()).toEqual({ error: 'invalid_grant' });
});

test('Notion signs in as its owner with no scopes, and takes the client secret as HTTP Basic', async () => {
  const to = new URL((await get('/authorize/notion?state=n1.49152')).headers.get('location') ?? '');
  expect(`${to.origin}${to.pathname}`).toBe('https://api.notion.com/v1/oauth/authorize');
  expect(Object.fromEntries(to.searchParams)).toEqual({
    client_id: 'notion-client',
    redirect_uri: `${BROKER}/callback/notion`,
    state: 'n1.49152',
    owner: 'user',
    response_type: 'code',
  });

  const { upstream, calls } = vendor(200, { access_token: 'at-1', refresh_token: 'rt-1' });
  await post('/token/notion', { grant_type: 'authorization_code', code: 'c1' }, upstream);
  await post('/token/notion', { grant_type: 'refresh_token', refresh_token: 'rt-1' }, upstream);
  const basic = `Basic ${btoa('notion-client:notion-secret')}`;
  expect(calls).toEqual([
    {
      url: 'https://api.notion.com/v1/oauth/token',
      body: {
        grant_type: 'authorization_code',
        code: 'c1',
        redirect_uri: `${BROKER}/callback/notion`,
      },
      authorization: basic,
    },
    {
      url: 'https://api.notion.com/v1/oauth/token',
      body: { grant_type: 'refresh_token', refresh_token: 'rt-1' },
      authorization: basic,
    },
  ]);
});

test('ClickUp signs in with no scopes, and takes the client id and secret in the JSON body', async () => {
  const to = new URL(
    (await get('/authorize/clickup?state=n1.49152')).headers.get('location') ?? '',
  );
  expect(`${to.origin}${to.pathname}`).toBe('https://app.clickup.com/api');
  expect(Object.fromEntries(to.searchParams)).toEqual({
    client_id: 'clickup-client',
    redirect_uri: `${BROKER}/callback/clickup`,
    state: 'n1.49152',
  });

  const { upstream, calls } = vendor(200, { access_token: 'at-1' });
  const answer = await post(
    '/token/clickup',
    { grant_type: 'authorization_code', code: 'c1' },
    upstream,
  );
  expect(await answer.json()).toEqual({ access_token: 'at-1' });
  expect(calls).toEqual([
    {
      url: 'https://api.clickup.com/api/v2/oauth/token',
      body: {
        grant_type: 'authorization_code',
        code: 'c1',
        client_id: 'clickup-client',
        client_secret: 'clickup-secret',
        redirect_uri: `${BROKER}/callback/clickup`,
      },
    },
  ]);
});

test('Linear asks for read and write with consent, and takes its token requests as a form', async () => {
  const to = new URL((await get('/authorize/linear?state=n1.49152')).headers.get('location') ?? '');
  expect(`${to.origin}${to.pathname}`).toBe('https://linear.app/oauth/authorize');
  expect(Object.fromEntries(to.searchParams)).toEqual({
    client_id: 'linear-client',
    scope: 'read,write',
    redirect_uri: `${BROKER}/callback/linear`,
    state: 'n1.49152',
    response_type: 'code',
    prompt: 'consent',
  });

  const token = {
    access_token: 'at-1',
    expires_in: 86399,
    refresh_token: 'rt-1',
    scope: 'read,write',
  };
  const { upstream, calls } = vendor(200, token);
  const answer = await post(
    '/token/linear',
    { grant_type: 'authorization_code', code: 'c1' },
    upstream,
  );
  expect(await answer.json()).toEqual(token);
  await post('/token/linear', { grant_type: 'refresh_token', refresh_token: 'rt-1' }, upstream);
  const client = { client_id: 'linear-client', client_secret: 'linear-secret' };
  expect(calls).toEqual([
    {
      url: 'https://api.linear.app/oauth/token',
      body: {
        grant_type: 'authorization_code',
        code: 'c1',
        ...client,
        redirect_uri: `${BROKER}/callback/linear`,
      },
      form: true,
    },
    {
      url: 'https://api.linear.app/oauth/token',
      body: { grant_type: 'refresh_token', refresh_token: 'rt-1', ...client },
      form: true,
    },
  ]);
});

test('GitHub signs in to its GitHub App with no scopes, and refreshes its 8-hour tokens as a form', async () => {
  const to = new URL((await get('/authorize/github?state=n1.49152')).headers.get('location') ?? '');
  expect(`${to.origin}${to.pathname}`).toBe('https://github.com/login/oauth/authorize');
  expect(Object.fromEntries(to.searchParams)).toEqual({
    client_id: 'github-client',
    redirect_uri: `${BROKER}/callback/github`,
    state: 'n1.49152',
  });

  const token = {
    access_token: 'ghu-1',
    expires_in: 28800,
    refresh_token: 'ghr-1',
    refresh_token_expires_in: 15897600,
    token_type: 'bearer',
    scope: '',
  };
  const { upstream, calls } = vendor(200, token);
  const answer = await post(
    '/token/github',
    { grant_type: 'authorization_code', code: 'c1' },
    upstream,
  );
  expect(await answer.json()).toEqual(token);
  await post('/token/github', { grant_type: 'refresh_token', refresh_token: 'ghr-1' }, upstream);
  const client = { client_id: 'github-client', client_secret: 'github-secret' };
  expect(calls).toEqual([
    {
      url: 'https://github.com/login/oauth/access_token',
      body: {
        grant_type: 'authorization_code',
        code: 'c1',
        ...client,
        redirect_uri: `${BROKER}/callback/github`,
      },
      form: true,
    },
    {
      url: 'https://github.com/login/oauth/access_token',
      body: { grant_type: 'refresh_token', refresh_token: 'ghr-1', ...client },
      form: true,
    },
  ]);
  // GitHub refuses a used refresh token with HTTP 200 and an error, passed back unchanged.
  const refused = vendor(200, { error: 'bad_refresh_token' });
  const again = await post(
    '/token/github',
    { grant_type: 'refresh_token', refresh_token: 'ghr-1' },
    refused.upstream,
  );
  expect([again.status, await again.json()]).toEqual([200, { error: 'bad_refresh_token' }]);
});

test('an unknown source is 404 and reaches no vendor', async () => {
  const { upstream, calls } = vendor();
  for (const answer of [
    await get('/authorize/asana?state=n1.49152'),
    await get('/callback/asana?code=c1&state=n1.49152'),
    await post('/token/asana', { grant_type: 'authorization_code', code: 'c1' }, upstream),
    await get('/authorize/toString?state=n1.49152'),
  ]) {
    expect(answer.status).toBe(404);
    expect(await answer.json()).toEqual({ error: 'unknown_source' });
  }
  expect(calls).toEqual([]);
});

test('a missing client id or secret is 500 not_configured', async () => {
  const { upstream, calls } = vendor();
  const noSecret = { ATLASSIAN_CLIENT_ID: 'client-1' };
  const exchange = await post(
    '/token/atlassian',
    { grant_type: 'authorization_code', code: 'c1' },
    upstream,
    noSecret,
  );
  expect(exchange.status).toBe(500);
  expect(await exchange.json()).toEqual({ error: 'not_configured' });
  expect((await get('/authorize/atlassian?state=n1.49152', {})).status).toBe(500);
  expect(calls).toEqual([]);
});

test('a token request that is not one of the two grants is 400', async () => {
  const { upstream, calls } = vendor();
  for (const body of [
    { grant_type: 'authorization_code' },
    { grant_type: 'refresh_token', refresh_token: '' },
    { grant_type: 'client_credentials' },
    'not json',
  ])
    expect((await post('/token/atlassian', body, upstream)).status).toBe(400);
  const raw = new Request(`${BROKER}/token/atlassian`, { method: 'POST', body: '{' });
  expect((await handle(raw, ENV, upstream)).status).toBe(400);
  expect(calls).toEqual([]);
});

test("the terms are a static page, and the privacy policy is the site's", async () => {
  const terms = await get('/terms');
  expect(terms.status).toBe(200);
  expect(terms.headers.get('content-type')).toBe('text/html; charset=utf-8');
  expect(await terms.text()).toContain('guillezorrilla');
  const privacy = await get('/privacy');
  expect(privacy.status).toBe(302);
  expect(privacy.headers.get('location')).toBe('https://mesaai.dev/privacy');
});

test('a vendor sends people back to the callback set for it, whichever address the app asked at', async () => {
  const callback = 'https://before.example.test/callback/github';
  const env = { ...ENV, GITHUB_CALLBACK: callback };
  for (const at of ['https://before.example.test', 'https://now.example.test']) {
    const { upstream, calls } = vendor();
    const ask = (path: string, init?: RequestInit) =>
      handle(new Request(`${at}${path}`, init), env, upstream);
    const redirectOf = async (source: string) => {
      const answer = await ask(`/authorize/${source}?state=n1.49152`);
      return new URL(answer.headers.get('location') ?? '').searchParams.get('redirect_uri');
    };
    expect(await redirectOf('github')).toBe(callback);
    // One with none set goes back to the address asked, as a self-hosted broker's does.
    expect(await redirectOf('linear')).toBe(`${at}/callback/linear`);
    // The vendor takes the code only with the callback the sign-in named.
    const body = JSON.stringify({ grant_type: 'authorization_code', code: 'c1' });
    await ask('/token/github', { method: 'POST', body });
    expect(calls[0]?.body).toMatchObject({ code: 'c1', redirect_uri: callback });
    // Either address relays the answer to Mesa.
    const back = await ask('/callback/github?code=c1&state=n1.49152');
    expect(back.headers.get('location')).toBe(
      'http://127.0.0.1:49152/callback?code=c1&state=n1.49152',
    );
  }
});

afterEach(() => vi.restoreAllMocks());

test('no console call carries the code, a token, or the secret across exchange, refresh, and callback', async () => {
  const spies = (['log', 'info', 'warn', 'error', 'debug'] as const).map((name) =>
    vi.spyOn(console, name).mockImplementation(() => {}),
  );
  const { upstream } = vendor(200, { access_token: 'at-1', refresh_token: 'rt-2' });
  await get('/callback/atlassian?code=c1&state=n1.49152');
  await post('/token/atlassian', { grant_type: 'authorization_code', code: 'c1' }, upstream);
  await post('/token/atlassian', { grant_type: 'refresh_token', refresh_token: 'rt-1' }, upstream);
  const said = spies.flatMap((spy) => spy.mock.calls.map((args) => JSON.stringify(args)));
  for (const secret of ['c1', 'at-1', 'rt-1', 'rt-2', 'secret-1'])
    expect(said.filter((line) => line.includes(secret))).toEqual([]);
});

const FEEDBACK = {
  message: 'The board\nloses my place',
  version: '0.2.15',
  build: '512',
  from: 'sessions',
};
const FEEDBACK_ENV: Env = { ...ENV, FEEDBACK_GITHUB_TOKEN: 'feedback-token' };
/** GitHub's issues endpoint, recording each request's URL, headers, and JSON body. */
function github(status = 201) {
  const calls: { url: string; headers: Headers; body: unknown }[] = [];
  const upstream: Upstream = async (url, init) => {
    calls.push({ url, headers: new Headers(init.headers), body: JSON.parse(String(init.body)) });
    return new Response(JSON.stringify({ number: 7, html_url: 'https://github.test/7' }), {
      status,
    });
  };
  return { upstream, calls };
}
const sendFeedback = (
  body: unknown,
  upstream: Upstream,
  env = FEEDBACK_ENV,
  limit?: Limit,
  origin = 'https://mesaai.dev',
) =>
  handle(
    new Request(`${BROKER}/feedback`, {
      method: 'POST',
      body: JSON.stringify(body),
      headers: { 'cf-connecting-ip': '203.0.113.9', origin },
    }),
    env,
    upstream,
    limit,
  );

test('feedback opens an issue in the private repo and answers only that it did', async () => {
  const gh = github();
  const answer = await sendFeedback(FEEDBACK, gh.upstream);
  expect(answer.status).toBe(201);
  expect(await answer.json()).toEqual({});
  expect(gh.calls).toHaveLength(1);
  expect(gh.calls[0]?.url).toBe('https://api.github.com/repos/guillezorrilla/mesa-feedback/issues');
  expect(gh.calls[0]?.headers.get('authorization')).toBe('Bearer feedback-token');
  expect(gh.calls[0]?.headers.get('user-agent')).toBe('mesa-broker');
  expect(gh.calls[0]?.body).toEqual({
    title: 'The board',
    body: 'The board\nloses my place\n\n---\nMesa 0.2.15 (build 512), from sessions',
  });
});

test('the share page alone may read whether its report arrived, sent as plain text', async () => {
  const gh = github();
  const report = { message: 'Reported share: x', version: 'web', build: 'web', from: 'share page' };
  const answer = await sendFeedback(report, gh.upstream);
  expect(answer.status).toBe(201);
  const reads = async (origin: string) =>
    (await sendFeedback(report, gh.upstream, FEEDBACK_ENV, undefined, origin)).headers.get(
      'access-control-allow-origin',
    );
  for (const site of ['https://mesaai.dev', 'https://mesa-hq.pages.dev'])
    expect(await reads(site)).toBe(site);
  expect(await reads('https://mesaai.dev.evil.example')).toBeNull();
  expect(gh.calls[0]?.body).toMatchObject({ title: 'Reported share: x' });
});

test('feedback goes to FEEDBACK_REPO when set, and its title is cut to 70 characters', async () => {
  const gh = github();
  const long = 'x'.repeat(90);
  await sendFeedback({ ...FEEDBACK, message: `  ${long}  ` }, gh.upstream, {
    ...FEEDBACK_ENV,
    FEEDBACK_REPO: 'someone/inbox',
  });
  expect(gh.calls[0]?.url).toBe('https://api.github.com/repos/someone/inbox/issues');
  expect(gh.calls[0]?.body).toMatchObject({ title: 'x'.repeat(70) });
});

test.each([
  ['an empty message', { ...FEEDBACK, message: '   ' }],
  ['a message over 5000 characters', { ...FEEDBACK, message: 'x'.repeat(5001) }],
  ['no version', { ...FEEDBACK, version: undefined }],
  ['a from over 40 characters', { ...FEEDBACK, from: 'x'.repeat(41) }],
  ['no body', undefined],
])('feedback with %s is 400 and reaches no one', async (_, body) => {
  const gh = github();
  const answer = await sendFeedback(body, gh.upstream);
  expect(answer.status).toBe(400);
  expect(gh.calls).toHaveLength(0);
});

test('feedback with no token is 500 not_configured; a GitHub failure is 502', async () => {
  const missing = await sendFeedback(FEEDBACK, github().upstream, ENV);
  expect(missing.status).toBe(500);
  expect(await missing.json()).toEqual({ error: 'not_configured' });
  expect((await sendFeedback(FEEDBACK, github(403).upstream)).status).toBe(502);
  const down: Upstream = async () => {
    throw new Error('offline');
  };
  expect((await sendFeedback(FEEDBACK, down)).status).toBe(502);
});

test('feedback past the limit for its IP is 429 and reaches no one', async () => {
  const gh = github();
  const keys: string[] = [];
  const answer = await sendFeedback(FEEDBACK, gh.upstream, FEEDBACK_ENV, async (key) => {
    keys.push(key);
    return false;
  });
  expect(answer.status).toBe(429);
  expect(keys).toEqual(['203.0.113.9']);
  expect(gh.calls).toHaveLength(0);
});

/**
 * A D1 over Node's SQLite with one of the broker's migrations applied, so the store's own SQL runs.
 * Imported by name so the Worker's types need no Node ones.
 */
async function sqliteD1(file = '../migrations/0001_installs.sql') {
  const [sqlite, fs] = ['node:sqlite', 'node:fs'];
  const { DatabaseSync } = await import(sqlite);
  const { readFileSync } = await import(fs);
  const db = new DatabaseSync(':memory:');
  db.exec(readFileSync(new URL(file, import.meta.url), 'utf8'));
  type Bound = { sql: string; values: unknown[] };
  const d1: D1 = {
    prepare: (sql) => ({ bind: (...values: unknown[]): Bound => ({ sql, values }) }),
    batch: async (statements) =>
      (statements as Bound[]).map(({ sql, values }) => ({
        results: db.prepare(sql).all(...values),
      })),
  };
  const rows = (table: string): Record<string, unknown>[] =>
    db.prepare(`SELECT * FROM ${table} ORDER BY id, version`).all();
  return { d1, rows, db };
}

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
      undefined,
      installs,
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
    undefined,
    {
      store: { save: () => Promise.reject(new Error('D1 down')), remove: async () => {} },
      limit: async () => true,
      now: () => new Date(),
    },
  );
  expect([failing.status, await failing.json()]).toEqual([500, { error: 'store_failed' }]);
});

// Pushes (#1016): the Mac posts a sealed notice to its pairing, and the broker sends APNs a push
// with the fixed alert and the ciphertext, signed with a token from APNS_KEY.

/** A P-256 key as a .p8 file holds it, and its public half to check a token's signature. */
async function apnsKey() {
  const pair = (await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, [
    'sign',
    'verify',
  ])) as CryptoKeyPair;
  const der = new Uint8Array(await crypto.subtle.exportKey('pkcs8', pair.privateKey));
  const pem = `-----BEGIN PRIVATE KEY-----\n${btoa(String.fromCharCode(...der))}\n-----END PRIVATE KEY-----\n`;
  return { pem, publicKey: pair.publicKey };
}

/** APNs, answering each push `answers` in turn (then 200) and recording what it was sent. */
function fakeApns(answers: { status: number; reason?: string }[] = []) {
  const pushes: { url: string; headers: Headers; body: Record<string, unknown> }[] = [];
  const upstream: Upstream = async (url, init) => {
    pushes.push({
      url,
      headers: new Headers(init.headers),
      body: JSON.parse(String(init.body)),
    });
    const answer = answers.shift() ?? { status: 200 };
    return new Response(answer.reason ? JSON.stringify({ reason: answer.reason }) : null, {
      status: answer.status,
    });
  };
  return { upstream, pushes };
}

const DEVICE = 'ab'.repeat(32);
const NOTICE = 'AQIDBAUGBwgJCgsM-sealed_notice';

async function pushing(answers: { status: number; reason?: string }[] = [], env: Env = {}) {
  const key = await apnsKey();
  const apns = fakeApns(answers);
  const clock = { now: new Date('2026-11-11T10:00:00Z') };
  const p = await paired({
    env: {
      APNS_KEY: key.pem,
      APNS_KEY_ID: 'KEY1234567',
      APNS_TEAM_ID: 'TEAM123456',
      APNS_TOPIC: 'com.example.mesa',
      ...env,
    },
    push: apnsPusher(apns.upstream, () => clock.now),
  });
  const register = (token = p.phoneToken, deviceToken = DEVICE) =>
    p.post(`/pairings/${p.pairingId}/device`, { deviceToken }, token);
  const push = (kind = 'input', notice = NOTICE, token = p.macToken) =>
    p.post(`/pairings/${p.pairingId}/push`, { kind, notice }, token);
  return { ...p, key, apns, clock, register, push };
}

/** A provider token's header and claims, after checking its ES256 signature. */
async function verified(authorization: string | null, publicKey: CryptoKey) {
  const bytes = (part = '') =>
    Uint8Array.from(atob(part.replaceAll('-', '+').replaceAll('_', '/')), (c) => c.charCodeAt(0));
  const [head, claims, signature] = (authorization ?? '').replace(/^bearer /, '').split('.');
  const ok = await crypto.subtle.verify(
    { name: 'ECDSA', hash: 'SHA-256' },
    publicKey,
    bytes(signature),
    new TextEncoder().encode(`${head}.${claims}`),
  );
  const decode = (part = '') => JSON.parse(new TextDecoder().decode(bytes(part)));
  return { ok, head: decode(head), claims: decode(claims) };
}

test('a push goes to the registered phone with the fixed alert, the ciphertext and a signed token', async () => {
  const p = await pushing();
  expect((await p.register()).status).toBe(204);
  expect(await p.push()).toEqual({ status: 200, body: { sent: true } });
  expect(await p.push('finished')).toEqual({ status: 200, body: { sent: true } });
  const [first, second] = p.apns.pushes;
  expect(first?.url).toBe(`https://api.push.apple.com/3/device/${DEVICE}`);
  expect(first?.headers.get('apns-push-type')).toBe('alert');
  expect(first?.headers.get('apns-topic')).toBe('com.example.mesa');
  expect(first?.body).toEqual({
    aps: { alert: 'A session needs you', 'mutable-content': 1, sound: 'default' },
    n: NOTICE,
  });
  expect(second?.body.aps).toMatchObject({ alert: 'A session finished' });
  const token = await verified(first?.headers.get('authorization') ?? null, p.key.publicKey);
  expect(token).toEqual({
    ok: true,
    head: { alg: 'ES256', kid: 'KEY1234567' },
    claims: { iss: 'TEAM123456', iat: Date.parse('2026-11-11T10:00:00Z') / 1000 },
  });
  // The same token for the hour, a new one after.
  expect(second?.headers.get('authorization')).toBe(first?.headers.get('authorization'));
  p.clock.now = new Date('2026-11-11T10:55:00Z');
  await p.push();
  const third = await verified(
    p.apns.pushes[2]?.headers.get('authorization') ?? null,
    p.key.publicKey,
  );
  expect(third.claims.iat).toBe(Date.parse('2026-11-11T10:55:00Z') / 1000);
});

test('a push is refused without a secret, a device, the Mac token, a known kind or a bounded notice', async () => {
  const unset = await pushing([], { APNS_TOPIC: undefined });
  await unset.register();
  expect(await unset.push()).toEqual({ status: 500, body: { error: 'not_configured' } });
  const p = await pushing();
  expect(await p.push()).toEqual({ status: 409, body: { error: 'no_device' } });
  expect((await p.register(p.macToken)).status).toBe(403);
  expect((await p.register(p.phoneToken, 'not-hex')).status).toBe(400);
  await p.register();
  expect((await p.push('input', NOTICE, p.phoneToken)).status).toBe(403);
  expect((await p.push('input', NOTICE, 'stranger')).status).toBe(401);
  expect((await p.push('chat')).status).toBe(400);
  expect((await p.push('input', 'x'.repeat(3073))).status).toBe(400);
  expect((await p.push('input', 'not base64!')).status).toBe(400);
  expect(p.apns.pushes).toEqual([]);
  expect(unset.apns.pushes).toEqual([]);
});

test("APNs' BadDeviceToken or Unregistered forgets the device token; another failure keeps it", async () => {
  const p = await pushing([
    { status: 500, reason: 'InternalServerError' },
    { status: 400, reason: 'BadDeviceToken' },
    { status: 410, reason: 'Unregistered' },
  ]);
  await p.register();
  expect(await p.push()).toEqual({
    status: 502,
    body: { error: 'apns_failed', reason: 'InternalServerError' },
  });
  expect(await p.push()).toEqual({ status: 410, body: { error: 'device_gone' } });
  expect(await p.push()).toEqual({ status: 409, body: { error: 'no_device' } });
  await p.register();
  expect(await p.push()).toEqual({ status: 410, body: { error: 'device_gone' } });
  expect(await p.push()).toEqual({ status: 409, body: { error: 'no_device' } });
  expect(p.apns.pushes).toHaveLength(3);
});

// Sealed shares (ADR-0041): kept for whoever has the link, inside caps no installation ID passes.

// Node 24 has no Uint8Array base64 yet; the Worker's runtime does (checked with wrangler dev).
const { Buffer: NodeBuffer } = await import(['node', 'buffer'].join(':'));
Uint8Array.prototype.toBase64 ??= function (this: Uint8Array) {
  return NodeBuffer.from(this).toString('base64url');
};
Uint8Array.fromBase64 ??= (text: string) => new Uint8Array(NodeBuffer.from(text, 'base64url'));

const SHARING_ENV: Env = { SHARES_ADDRESS_KEY: 'address-key', SHARES_ADMIN_TOKEN: 'admin-1' };
const sealed = (size = 40, fill = 7) => new Uint8Array(size).fill(fill);

async function sharesBroker(env: Env = {}, limits: { uploads?: Limit; views?: Limit } = {}) {
  const { d1, db } = await sqliteD1('../migrations-shares/0001_shares.sql');
  const clock = { now: new Date('2026-12-21T10:00:00.000Z') };
  const store = d1Shares(d1);
  const allowed: Limit = async () => true;
  const deps: SharesDeps = {
    store,
    uploads: limits.uploads ?? allowed,
    views: limits.views ?? allowed,
    now: () => clock.now,
  };
  const send = (
    method: string,
    path: string,
    {
      body,
      token,
      ip = '203.0.113.7',
      origin,
      env: also,
    }: { body?: BodyInit; token?: string; ip?: string; origin?: string; env?: Env } = {},
  ) =>
    handle(
      new Request(`${BROKER}${path}`, {
        method,
        ...(body === undefined ? {} : { body }),
        headers: {
          'cf-connecting-ip': ip,
          ...(token ? { authorization: `Bearer ${token}` } : {}),
          ...(origin ? { origin } : {}),
        },
      }),
      { ...SHARING_ENV, ...env, ...also },
      vendor().upstream,
      undefined,
      undefined,
      undefined,
      deps,
    );
  const create = async (body: BodyInit = sealed(), path = '/shares', ip?: string) => {
    const answer = await send('POST', path, { body, ip });
    return { status: answer.status, answer, ...((await answer.clone().json()) as Kept) };
  };
  const held = () => db.prepare('SELECT chars FROM shares_held').get().chars as number;
  return { send, create, store, db, clock, held };
}
type Kept = {
  id: string;
  ownerToken: string;
  expiresAt: string;
  error?: string;
  scope?: string;
  resetsAt?: string;
};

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
  const streamed = await handle(
    new Request(`${BROKER}/shares`, {
      method: 'POST',
      body: endless,
      duplex: 'half',
    } as RequestInit),
    SHARING_ENV,
    vendor().upstream,
    undefined,
    undefined,
    undefined,
    {
      store: d1Shares({} as D1),
      uploads: async () => true,
      views: async () => true,
      now: () => new Date(),
    },
  );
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

test('SHARING=off refuses uploads and views before D1, and still removes', async () => {
  const on = await sharesBroker();
  const { id, ownerToken: token } = await on.create();
  const deps: SharesDeps = {
    store: { ...on.store, read: () => assertNever(), write: () => assertNever() },
    uploads: () => assertNever(),
    views: async () => true,
    now: () => new Date(),
  };
  const send = (method: string, path: string, body?: BodyInit) =>
    handle(
      new Request(`${BROKER}${path}`, {
        method,
        body,
        headers: { authorization: `Bearer ${token}` },
      }),
      { ...SHARING_ENV, SHARING: 'off' },
      vendor().upstream,
      undefined,
      undefined,
      undefined,
      deps,
    );
  for (const answer of [
    await send('POST', '/shares', sealed()),
    await send('PUT', `/shares/${id}`, sealed()),
    await send('GET', `/shares/${id}`),
  ])
    expect([answer.status, await answer.json()]).toEqual([503, { error: 'sharing_off' }]);
  expect((await send('DELETE', `/shares/${id}`)).status).toBe(204);
});
const assertNever = (): never => {
  throw new Error('reached');
};

test('the owner reads how much is held and nothing of what', async () => {
  const { create, send } = await sharesBroker();
  await create();
  await create(sealed(60));
  const read = await send('GET', '/shares', { token: 'admin-1' });
  expect([read.status, await read.json()]).toEqual([200, { shares: 2, bytes: 100 }]);
  expect((await send('GET', '/shares')).status).toBe(401);
  expect((await send('GET', '/shares', { token: 'admin-2' })).status).toBe(401);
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

test('no console call is made while a share is kept, read and removed', async () => {
  const spies = (['log', 'info', 'warn', 'error', 'debug'] as const).map((name) =>
    vi.spyOn(console, name).mockImplementation(() => {}),
  );
  const { create, send } = await sharesBroker();
  const { id, ownerToken: token } = await create();
  await send('GET', `/shares/${id}`);
  await send('DELETE', `/shares/${id}`, { token });
  for (const spy of spies) expect(spy).not.toHaveBeenCalled();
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
  const message = `${name} must be a whole number from 1 to ${most}`;
  for (const [method, path] of [
    ['GET', '/about'],
    ['POST', '/shares'],
    ['GET', '/authorize/github?state=n1.49152'],
  ] as const) {
    const answer = await send(method, path);
    expect([answer.status, await answer.json()]).toEqual([500, { error: 'bad_limits', message }]);
  }
  expect(db.prepare('SELECT COUNT(*) AS n FROM shares').get().n).toBe(0);
});

test('a broker says which of its parts are set up, and no value of a secret', async () => {
  const bare = await handle(new Request(`${BROKER}/about`), {}, vendor().upstream);
  expect(await bare.json()).toEqual({
    broker: 'mesa',
    sources: [],
    shareMaxBytes: null,
    phone: false,
    notifications: false,
    feedback: false,
  });
  const { send } = await sharesBroker({
    SHARE_MAX_KB: '700',
    GITHUB_CLIENT_ID: 'github-client',
    GITHUB_CLIENT_SECRET: 'github-secret',
    // Half set up is not set up.
    LINEAR_CLIENT_ID: 'linear-client',
  });
  const answer = await send('GET', '/about');
  const said = await answer.text();
  expect(JSON.parse(said)).toMatchObject({ sources: ['github'], shareMaxBytes: 700_000 });
  expect(said).not.toMatch(/github-(client|secret)/);
  const off = await send('GET', '/about', { env: { SHARING: 'off' } });
  expect(await off.json()).toMatchObject({ shareMaxBytes: null });
});
