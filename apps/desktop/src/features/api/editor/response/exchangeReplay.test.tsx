// @vitest-environment happy-dom
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import {
  attached,
  button,
  choose,
  click,
  deferred,
  envelope,
  failure,
  fakeBridge,
  fill,
  labelled,
  menuItems,
  press,
  radio,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { ApiStudioScreen } from '../../ApiStudioScreen';

// Where the last test left its workspace is kept.
beforeEach(() => localStorage.clear());

test('exchange replay keeps the pinned failure and its timing through draft edits, then clears both', async () => {
  const settings = {
    timeoutMs: 30000,
    httpVersion: 'Auto',
    verifyTls: true,
    followRedirects: false,
    maxRedirects: 10,
  };
  const request = {
    id: 'r',
    name: 'Create',
    method: 'POST',
    auth: 'inherit',
    url: 'https://shop.invalid/orders',
    headers: [],
    body: '',
    folder: '',
    description: '',
    settings,
  };
  const collection = {
    authorization: {
      '': { key: 'Authorization', value: 'Bearer {{token}}', enabled: true, description: '' },
    },
    id: 'c',
    name: 'Shop',
    requests: [request],
    variables: [],
    description: '',
  };
  const workspace = {
    id: 'w',
    name: 'Local',
    collections: [collection],
    environments: [],
    view: { current: 'r', tabs: ['r'] },
  };
  const attempts: string[] = [];
  const { bridge, calls } = fakeBridge({
    'api list': () => envelope({ revision: 1, workspaces: [workspace] }),
    'api send': (_, input) => {
      const { attempt, request: sent, connection, once } = JSON.parse(input ?? '{}');
      expect(connection.origin).toBe(new URL(sent.url).origin);
      expect(once[0].value).toBe('invented-secret');
      expect(JSON.stringify(sent)).not.toContain('invented-secret');
      attempts.push(attempt);
      const status = sent.url === request.url ? 422 : 201;
      const body = status === 422 ? '{"error":"invalid"}' : '{"saved":true}';
      return envelope({
        status,
        reasonPhrase: status === 422 ? 'Unprocessable Entity' : 'Created',
        elapsedMs: status === 422 ? 32 : 17,
        bytes: body.length,
        body,
        headers: [],
        exchange: {
          settings: sent.settings,
          secure: true,
          originId: new URL(sent.url).origin,
          method: 'POST',
          route: '/:segment',
          inputBytes: 0,
          hops: [
            {
              method: 'POST',
              status,
              protocol: 'HTTP/2',
              cookies: [],
              timing: { dns: 1, connect: 2, tls: 2, waiting: 12, download: 0 },
            },
          ],
        },
      });
    },
  });
  await renderWithMesa(
    <ApiStudioScreen projects={[]} sessions={[]} onFile={() => {}} onSession={() => {}} />,
    bridge,
  );
  await attached();
  const response = () => document.querySelector('section[aria-label="Response"]')?.textContent;
  await click(labelled('Expand response'));
  expect(labelled('Restore editor')?.getAttribute('aria-expanded')).toBe('true');
  await click(labelled('Restore editor'));
  await click(button('Send'));
  expect((document.getElementById('api-once-0') as HTMLInputElement).value).toBe('');
  await fill('api-once-0', 'invented-secret');
  await click(button('Send request'));
  expect(response()).toContain('HTTP 422');
  expect(response()).toContain('Unprocessable Entity');
  await click(button('Review Body'));
  expect(document.querySelector('[aria-label="Request Body"]')).toBeTruthy();
  expect(attempts).toHaveLength(1);
  await press(labelled('Expand response'), 'f', { metaKey: true });
  expect(document.activeElement).toBe(labelled('Find in response'));
  await press(document.activeElement, 'Escape');
  expect(labelled('Find in response')?.tagName).toBe('BUTTON');
  await click(labelled('Pin response to compare'));
  await fill(
    document.querySelector<HTMLInputElement>('[aria-label="Request URL"]'),
    'https://fixed.invalid/corrected',
  );
  await click(tab('Settings'));
  const timeout = () => {
    const field = document.querySelector<HTMLInputElement>('input[id$="timeout"]');
    if (!field) throw new Error('Request timeout is missing');
    return field;
  };
  await act(async () => timeout().focus());
  await fill(timeout(), '1000');
  await act(async () => timeout().blur());
  await click(radio('Workspace defaults'));
  await act(async () => timeout().focus());
  await fill(timeout(), '1000');
  await fill(timeout(), '10000');
  await act(async () => timeout().blur());
  await click(radio('This request'));
  expect(timeout().value).toBe('1000');
  expect(response()).toContain('Draft or settings changed');
  await click(tab('Timing'));
  expect(response()).toContain('30000 ms');
  expect(response()).toContain('12 ms');
  await click(button('Send'));
  expect((document.getElementById('api-once-0') as HTMLInputElement).value).toBe('');
  await fill('api-once-0', 'invented-secret');
  await click(button('Send request'));
  expect(response()).toContain('1000 ms');
  await click(tab('Compare'));
  expect(response()).toContain('Pinned response / HTTP 422 to HTTP 201');
  expect(response()).toContain('invalid');
  expect(response()).toContain('saved');
  expect(response()).toContain('Destination origin changed');
  await click(labelled('Response history'));
  await click(menuItems().find((item) => item.textContent?.includes('422')));
  expect(response()).toContain('Earlier response / Pinned response');
  expect(response()).toContain('Draft or settings changed');
  await click(tab('Timing'));
  expect(response()).toContain('30000 ms');
  await click(labelled('Response history'));
  await click(menuItems().find((item) => item.textContent === 'Clear all history'));
  await click(button('Clear history'));
  expect(response()).toContain('Send a request');
  expect(labelled('Response history')).toBeUndefined();
  expect(attempts).toHaveLength(2);
  expect(new Set(attempts).size).toBe(2);
  expect(calls.some((args) => args.includes('save'))).toBe(false);
  expect(JSON.stringify(calls)).not.toContain('invented-secret');
});

test('exchange replay prompts once for inherited credentials and request overrides', async () => {
  const request = {
    id: 'r',
    name: 'List',
    folder: 'Shop/Orders',
    description: '',
    method: 'GET',
    url: 'https://shop.invalid/orders',
    headers: [],
    auth: 'inherit',
    body: '',
    settings: {
      timeoutMs: 30000,
      httpVersion: 'Auto',
      verifyTls: true,
      followRedirects: false,
      maxRedirects: 10,
    },
  };
  const collection = {
    id: 'c',
    name: 'Demo',
    description: '',
    variables: [],
    requests: [request],
    authorization: { '': 'awsSigV4', Shop: 'basic' },
  };
  const workspace = {
    id: 'w',
    name: 'Local',
    collections: [collection],
    environments: [],
    view: { current: 'r', tabs: ['r'] },
  };
  const providers = [
    ['JWT (HS256)', 'jwt', ['issuer', 'audience', 'signingSecret']],
    ['ASAP (RS256)', 'asap', ['issuer', 'audience', 'keyId', 'privateKey']],
    ['OAuth 1.0 (HMAC-SHA1)', 'oauth1', ['consumerKey', 'consumerSecret', 'token', 'tokenSecret']],
    ['Local OAuth 2.0 (PKCE)', 'oauth2Pkce', ['authorizeUrl', 'tokenUrl', 'clientId']],
    ['OAuth 2.0 access token', 'oauth2', ['accessToken']],
    ['Hawk (SHA-256)', 'hawk', ['hawkId', 'hawkKey']],
    ['Akamai EdgeGrid', 'edgeGrid', ['clientToken', 'clientSecret', 'accessToken']],
  ] as const;
  let saved = false;
  const sent: string[] = [];
  const { bridge, calls } = fakeBridge({
    'api list': () => envelope({ revision: 1, workspaces: [workspace] }),
    'api save': (_, input) => {
      expect(input).not.toContain('invented-');
      expect(input).not.toContain('credentials');
      saved = true;
      return envelope({ revision: 2, workspaces: [workspace] });
    },
    'api send': (_, input) => {
      const { connection, ...definition } = JSON.parse(input ?? '{}');
      expect(connection.origin).toBe('https://shop.invalid');
      expect(JSON.stringify(definition)).not.toContain('invented-');
      const provider = providers.find(([, scheme]) => scheme === definition.request.auth);
      if (provider) {
        expect(connection.credentials).toEqual(
          Object.fromEntries(provider[2].map((key) => [key, 'invented-value'])),
        );
      } else if (definition.request.auth === 'awsSigV4') {
        expect(connection.credentials).toEqual({
          accessKey: 'invented-value',
          secretKey: 'invented-value',
          service: 'invented-value',
          region: 'invented-value',
        });
      } else {
        expect(connection.credentials).toEqual({
          username: 'invented-user',
          password: 'invented-password',
        });
      }
      sent.push(definition.request.auth);
      return envelope({ status: 200, elapsedMs: 1, bytes: 0, headers: [], body: '' });
    },
  });
  await renderWithMesa(
    <ApiStudioScreen projects={[]} sessions={[]} onSession={() => {}} onFile={() => {}} />,
    bridge,
  );
  await attached();
  await click(tab('Authorization'));
  expect(radio('Inherit')?.getAttribute('aria-checked')).toBe('true');
  for (const method of ['Inherit', 'Basic', 'Digest', 'NTLM']) {
    await click(radio(method));
    await click(button('Send'));
    const password = document.querySelector<HTMLInputElement>('#credential-password');
    expect(password?.type).toBe('password');
    expect(password?.value).toBe('');
    await fill('credential-username', 'invented-user');
    expect(button('Send request')?.disabled).toBe(true);
    await fill('credential-password', 'invented-password');
    await click(button('Send request'));
    expect(document.body.textContent).not.toContain('invented-');
  }
  expect(sent).toEqual(['inherit', 'basic', 'digest', 'ntlm']);
  await click(radio('AWS Signature V4'));
  await click(button('Send'));
  for (const name of ['accessKey', 'secretKey', 'service', 'region'])
    await fill(`credential-${name}`, 'invented-value');
  expect(button('Send request')?.disabled).toBe(false);
  expect(document.querySelector<HTMLInputElement>('#credential-sessionToken')?.type).toBe(
    'password',
  );
  await click(button('Send request'));
  expect(sent.at(-1)).toBe('awsSigV4');
  for (const [label, scheme, keys] of providers) {
    await click(radio(label));
    await click(button('Send'));
    expect(button('Send request')?.disabled).toBe(true);
    for (const key of keys) {
      const field = document.querySelector<HTMLInputElement>(`#credential-${key}`);
      expect(field?.type).toBe(key.endsWith('Url') ? 'text' : 'password');
      expect(field?.value).toBe('');
      await fill(`credential-${key}`, 'invented-value');
    }
    await click(button('Send request'));
    expect(sent.at(-1)).toBe(scheme);
  }
  await click(button('Save all'));
  expect(saved).toBe(true);
  expect(JSON.stringify(calls)).not.toContain('invented-');
});

test('exchange replay keeps timed out records separate and cancels only the current write', async () => {
  const request = {
    id: 'r',
    name: 'Events',
    folder: 'Shop/Events',
    description: '',
    method: 'POST',
    url: 'https://shop.invalid/events',
    auth: 'inherit',
    headers: [],
    body: '',
    settings: {
      timeoutMs: 1000,
      httpVersion: 'Auto',
      verifyTls: true,
      followRedirects: false,
      maxRedirects: 0,
    },
  };
  const collection = {
    id: 'c',
    name: 'Shop',
    description: '',
    variables: [],
    requests: [request],
    authorization: { '': 'basic', Shop: 'none' },
  };
  const workspace = {
    id: 'w',
    name: 'Local',
    collections: [collection],
    environments: [],
    view: { current: 'r', tabs: ['r'] },
  };
  const pending = deferred();
  const sends: string[] = [];
  const cancels: string[] = [];
  const { bridge } = fakeBridge({
    'api list': () => envelope({ revision: 1, workspaces: [workspace] }),
    'api send': (_, input) => {
      const data = JSON.parse(input ?? '{}');
      if (data.cancel) {
        cancels.push(data.cancel);
        if (cancels.length === 1) return envelope({ cancelled: false });
        pending.resolve(
          failure('Request cancelled. Write outcome unknown.', 'internal', {
            reason: 'api_transport',
          }),
        );
        return envelope({ cancelled: true });
      }
      expect(data.connection.credentials).toBeUndefined();
      expect(data.authorization.Shop).toBe('none');
      sends.push(data.attempt);
      if (sends.length > 1) return pending.promise;
      return failure('Request timed out. Write outcome unknown.', 'internal', {
        reason: 'api_transport',
        partial: {
          status: 200,
          elapsedMs: 1024,
          bytes: 48,
          exchange: {
            incomplete: true,
            settings: data.request.settings,
            secure: true,
            method: 'POST',
            route: '/:segment',
            inputBytes: 0,
            hops: [{ method: 'POST', status: 200, protocol: 'HTTP/2', cookies: [], timing: null }],
          },
          headers: [{ key: 'content-type', value: 'text/event-stream' }],
          body: 'event: next\r\ndata: one\r\n\r\ndata: {"event":"accepted"}\r\n\r\n',
        },
      });
    },
  });
  await renderWithMesa(
    <ApiStudioScreen projects={[]} sessions={[]} onSession={() => {}} onFile={() => {}} />,
    bridge,
  );
  await attached();
  const send = async () => {
    await click(button('Send'));
    await click(button('Send request'));
  };
  await send();
  const response = () => document.querySelector('section[aria-label="Response"]');
  expect(response()?.textContent).toContain('Partial stream');
  expect(response()?.querySelectorAll('pre')).toHaveLength(2);
  expect(response()?.textContent).toContain('HTTP 200');
  expect(response()?.textContent).toContain('Received 48 B in 1024 ms');
  expect(response()?.textContent).toContain('"event": "accepted"');
  expect(response()?.textContent).toContain('Write outcome unknown');
  await choose(labelled('Response format'), 'Raw');
  expect(response()?.textContent).toContain('data: {"event":"accepted"}');
  await click(tab('Headers 1'));
  expect(response()?.textContent).toContain('content-type');
  await click(tab('Timing'));
  expect(response()?.textContent).toContain('1000 ms');
  await click(button('Review timeout'));
  expect(tab('Settings')?.getAttribute('aria-selected')).toBe('true');
  expect(labelled('Save as example')).toBeUndefined();
  await send();
  await click(button('Cancel'));
  expect(response()?.textContent).toContain('Cancellation was not confirmed');
  await click(button('Cancel'));
  expect(response()?.textContent).toContain('Write outcome unknown');
  expect(response()?.textContent).not.toContain('Partial stream');
  expect(sends).toHaveLength(2);
  expect(cancels).toEqual([sends[1], sends[1]]);
});
