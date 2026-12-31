// @vitest-environment happy-dom
import type { ApiRequest } from '@mesa/core/browser';
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import {
  authType,
  button,
  choose,
  chooseAuth,
  click,
  envelope,
  fakeBridge,
  fill,
  press,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { RequestPanel } from './RequestPanel';
import { useTypedStore } from './send/useTypedStore';
import { initialSettings } from './settings';

const start: ApiRequest = {
  id: 'r',
  folder: '',
  name: 'List ships',
  method: 'GET',
  url: 'https://one.invalid/ships',
  body: '',
  description: '',
  headers: [],
  settings: initialSettings,
};
const key = { key: 'shopKey', value: 'from-variable', enabled: true, description: '' };
const named = { ...key, key: 'shopToken', value: 'invented-token' };

async function editor(replies: Parameters<typeof fakeBridge>[0] = {}, workspace?: string) {
  const sent: { once?: unknown; connection?: { origin: string; credentials?: object } }[] = [];
  let current = start;
  let change!: (next: ApiRequest) => void;
  const { bridge, calls } = fakeBridge(replies);
  function Editor() {
    const [request, set] = useState(start);
    const typedStore = useTypedStore(workspace);
    current = request;
    change = set;
    return (
      <RequestPanel
        request={request}
        typedStore={typedStore}
        variables={[key, named]}
        scope={{
          collection: { id: 'c', name: 'Fleet', variables: [key] },
          change: () => {},
          jump: () => {},
        }}
        busy={false}
        onChange={set}
        onSend={async (send = {}) => void sent.push(send)}
      />
    );
  }
  await renderWithMesa(<Editor />, bridge);
  await click(tab('Authorization'));
  return {
    sent,
    calls,
    current: () => current,
    set: (part: Partial<ApiRequest>) => change({ ...current, ...part }),
    move: (url: string) => act(async () => change({ ...current, url })),
  };
}
const field = (name: string) =>
  document.querySelector<HTMLInputElement>(`[aria-label="Authorization"] [id$="${name}"]`);
const asking = () => !!document.querySelector('[role="dialog"]');

test('a typed token is sent without a question, stays out of the request, and never follows the URL', async () => {
  const s = await editor();
  expect(document.body.textContent).toContain('This request does not use any authorization.');
  await chooseAuth('bearer');
  await fill(field('value'), 'invented-token');
  await click(button('Send'));
  expect(asking()).toBe(false);
  expect(s.sent.at(-1)).toMatchObject({
    once: [{ key: 'token', value: 'invented-token' }],
    connection: { origin: 'https://one.invalid' },
  });
  expect(JSON.stringify(s.current())).not.toContain('invented');
  await s.move('https://two.invalid/ships');
  expect(field('value')?.value).toBe('');
  expect(document.body.textContent).toContain('are for https://one.invalid');
  await click(button('Send'));
  expect(asking()).toBe(true);
  expect(document.querySelector<HTMLInputElement>('#api-once-0')?.value).toBe('');
  expect(s.sent).toHaveLength(1);
  await click(button('Cancel'));
  await s.move(start.url);
  expect(field('value')?.value).toBe('invented-token');
});

test('scheme options, a variable and the query placement reach the send', async () => {
  const s = await editor();
  await chooseAuth('jwt');
  await fill(field('signingKey'), '{{shopKey}}');
  await choose(field('algorithm') ?? undefined, 'HS512');
  await choose(field('place') ?? undefined, 'url');
  await click(button('Send'));
  expect(s.sent.at(-1)?.connection?.credentials).toEqual({
    signingKey: 'from-variable',
    payload: '{}',
    algorithm: 'HS512',
    query: 'token',
  });
  await chooseAuth('key');
  await choose(field('place') ?? undefined, 'url');
  expect(s.current()).toMatchObject({
    url: 'https://one.invalid/ships?api_key={{apiKey}}',
    headers: [],
  });
  expect(authType()?.value).toBe('key');
  await click(button('Send'));
  expect(asking()).toBe(true);
  await click(button('Cancel'));
  await choose(field('place') ?? undefined, 'header');
  expect(s.current()).toEqual({
    ...start,
    auth: undefined,
    headers: [
      {
        key: 'X-API-Key',
        value: '{{apiKey}}',
        enabled: true,
        description: 'API key authorization',
      },
    ],
  });
  await chooseAuth('none');
  expect(s.current().url).toBe(start.url);
});

test('a variable is filled in the send dialog too, and one without a value stops it', async () => {
  const s = await editor();
  await act(async () => s.set({ settings: { ...initialSettings, cookies: true } }));
  await chooseAuth('basic');
  await fill(field('username'), 'reef');
  await fill(field('password'), '{{nowhere}}');
  await click(button('Send'));
  expect(document.body.textContent).toContain('A variable named here has no value.');
  expect(button('Send request')?.disabled).toBe(true);
  await fill(document.querySelector<HTMLInputElement>('#credential-password'), '{{shopKey}}');
  await click(button('Send request'));
  expect(s.sent.at(-1)?.connection?.credentials).toEqual({
    username: 'reef',
    password: 'from-variable',
  });
});

test('a new OAuth 2 token fills the access token, and a refusal is shown', async () => {
  let refuse = true;
  let arrive = () => {};
  const asked: Record<string, unknown>[] = [];
  const s = await editor({
    'api token': async (_, input) => {
      if (!refuse) await new Promise<void>((done) => (arrive = done));
      asked.push(JSON.parse(input ?? ''));
      return refuse
        ? {
            ok: false,
            error: { code: 'usage', message: 'The provider refused: invalid_client.' },
          }
        : envelope({
            accessToken: 'invented-access',
            tokenType: 'bearer',
            refreshToken: 'invented-refresh',
            expiresIn: 60,
            scope: null,
          });
    },
  });
  await chooseAuth('oauth2');
  await choose(field('token-grant') ?? undefined, 'clientCredentials');
  await fill(field('token-tokenUrl'), 'https://id.invalid/token');
  await fill(field('token-clientId'), 'reef');
  await fill(field('token-clientSecret'), 'invented-secret');
  await click(button('Get new access token'));
  expect(document.body.textContent).toContain('invalid_client');
  refuse = false;
  await click(button('Get new access token'));
  // What is typed while the browser is open stays.
  await fill(field('headerPrefix'), 'Token');
  await act(async () => arrive());
  expect(asked.at(-1)).toMatchObject({
    grant: 'clientCredentials',
    clientSecret: 'invented-secret',
    clientInBody: false,
  });
  expect(field('accessToken')?.value).toBe('invented-access');
  expect(field('headerPrefix')?.value).toBe('Token');
  await click(button('Refresh token'));
  await act(async () => arrive());
  expect(asked.at(-1)).toMatchObject({ grant: 'refreshToken', refreshToken: 'invented-refresh' });
  await click(button('Send'));
  expect(s.sent.at(-1)?.connection?.credentials).toEqual({
    accessToken: 'invented-access',
    headerPrefix: 'Token',
  });
  expect(JSON.stringify(s.calls)).not.toContain('invented');
});

test('two braces in a masked token list the variables, and the picked one is saved in the request', async () => {
  const s = await editor();
  await chooseAuth('bearer');
  const token = field('value');
  await fill(token, 'abc');
  expect(token?.type).toBe('password');
  await fill(token, '{{');
  expect(token?.type).toBe('text');
  const options = () => [...document.querySelectorAll('[role="option"]')].map((o) => o.textContent);
  expect(options()).toEqual(['shopKey••••••••', 'shopToken••••••••']);
  await fill(token, '{{tok');
  expect(options()).toHaveLength(1);
  await press(token, 'Enter');
  expect(options()).toEqual([]);
  expect(token?.value).toBe('{{shopToken}}');
  expect(s.current().headers[0]?.value).toBe('Bearer {{shopToken}}');
  await click(button('Send'));
  expect(asking()).toBe(false);
  expect(s.sent.at(-1)?.once).toMatchObject([{ key: 'shopToken', value: 'invented-token' }]);
  // Another address keeps the variable. A person confirms it there once.
  await s.move('https://two.invalid/ships');
  expect(field('value')?.value).toBe('{{shopToken}}');
  await click(button('Send'));
  expect(asking()).toBe(true);
  await click(button('Send request'));
  await click(button('Send'));
  expect(asking()).toBe(false);
  expect(s.sent.at(-1)?.connection?.origin).toBe('https://two.invalid');
});

test('typed authorization is saved apart from the request and read back', async () => {
  let kept: Record<string, Record<string, unknown>> = {};
  const secrets = (_: string[], input?: string) => {
    const { set } = JSON.parse(input ?? '{}');
    kept = { ...kept, ...set };
    return envelope({ auth: kept });
  };
  const s = await editor({ 'api secrets': secrets }, 'w');
  await chooseAuth('bearer');
  await fill(field('value'), 'invented-token');
  await act(() => new Promise((done) => setTimeout(done, 700)));
  expect(Object.values(kept.r ?? {})).toMatchObject([
    { origin: 'https://one.invalid', values: { token: 'invented-token' } },
  ]);
  expect(JSON.stringify(s.calls)).not.toContain('invented');
  document.body.replaceChildren();
  await editor({ 'api secrets': secrets }, 'w');
  await chooseAuth('bearer');
  expect(field('value')?.value).toBe('invented-token');
});

test('a token typed without an address goes to the first one only, and a failed save is tried again', async () => {
  let locked = true;
  let kept: Record<string, Record<string, unknown>> = {};
  const s = await editor(
    {
      'api secrets': (_, input) => {
        const { set } = JSON.parse(input ?? '{}');
        if (set && locked)
          return { ok: false, error: { code: 'internal', message: 'The Keychain is locked.' } };
        kept = { ...kept, ...set };
        return envelope({ auth: {} });
      },
      'api token': () =>
        envelope({ accessToken: 'invented-new', refreshToken: null, expiresIn: null }),
    },
    'w',
  );
  const settled = () => act(() => new Promise((done) => setTimeout(done, 700)));
  await s.move('');
  await chooseAuth('oauth2');
  await fill(field('accessToken'), 'invented-old');
  await choose(field('token-grant') ?? undefined, 'clientCredentials');
  await fill(field('token-tokenUrl'), 'https://id.invalid/token');
  await fill(field('token-clientId'), 'reef');
  await fill(field('token-clientSecret'), 'invented-secret');
  await settled();
  expect(document.body.textContent).toContain('Not saved. The Keychain is locked.');
  await s.move(start.url);
  await click(button('Get new access token'));
  expect(field('accessToken')?.value).toBe('invented-new');
  await s.move('https://two.invalid/ships');
  expect(field('accessToken')?.value).toBe('');
  locked = false;
  await settled();
  expect(document.body.textContent).not.toContain('Not saved');
  const saved = Object.values(kept.r ?? {});
  expect(saved).toContainEqual(expect.objectContaining({ origin: 'https://one.invalid' }));
  expect(JSON.stringify(saved)).not.toContain('invented-old');
});
