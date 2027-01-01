import { afterEach, expect, test, vi } from 'vitest';
import { handle } from '../broker.js';
import { BROKER, consoleSpies, ENV, get, post, vendor } from '../broker-harness.js';

afterEach(() => vi.restoreAllMocks());

test('authorize sends the browser to Atlassian with the client id, scopes, callback, and state', async () => {
  const answer = await get('/authorize/atlassian?state=n1.49152');
  expect(answer.status).toBe(302);
  const to = new URL(answer.headers.get('location') ?? '');
  expect(`${to.origin}${to.pathname}`).toBe('https://auth.atlassian.com/authorize');
  expect(Object.fromEntries(to.searchParams)).toEqual({
    client_id: 'client-1',
    scope:
      'read:jira-work write:jira-work read:jira-user read:board-scope:jira-software read:board-scope.admin:jira-software read:sprint:jira-software read:project:jira read:page:confluence read:space:confluence read:hierarchical-content:confluence search:confluence read:me offline_access',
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

test('no console call carries the code, a token, or the secret across exchange, refresh, and callback', async () => {
  const spies = consoleSpies();
  const { upstream } = vendor(200, { access_token: 'at-1', refresh_token: 'rt-2' });
  await get('/callback/atlassian?code=c1&state=n1.49152');
  await post('/token/atlassian', { grant_type: 'authorization_code', code: 'c1' }, upstream);
  await post('/token/atlassian', { grant_type: 'refresh_token', refresh_token: 'rt-1' }, upstream);
  const said = spies.flatMap((spy) => spy.mock.calls.map((args) => JSON.stringify(args)));
  for (const secret of ['c1', 'at-1', 'rt-1', 'rt-2', 'secret-1'])
    expect(said.filter((line) => line.includes(secret))).toEqual([]);
});
