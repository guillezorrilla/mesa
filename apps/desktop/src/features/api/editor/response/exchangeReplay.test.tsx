// @vitest-environment happy-dom
import { act } from 'react';
import { expect, test } from 'vitest';
import {
  attached,
  button,
  click,
  envelope,
  fakeBridge,
  fill,
  labelled,
  menuItems,
  radio,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { ApiStudioScreen } from '../../ApiStudioScreen';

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
      expect(connection.origin).toBe('https://shop.invalid');
      expect(once[0].value).toBe('invented-secret');
      expect(JSON.stringify(sent)).not.toContain('invented-secret');
      attempts.push(attempt);
      const status = sent.url === request.url ? 422 : 201;
      const body = status === 422 ? '{"error":"invalid"}' : '{"saved":true}';
      return envelope({
        status,
        elapsedMs: status === 422 ? 32 : 17,
        bytes: body.length,
        body,
        headers: [],
        exchange: {
          settings: sent.settings,
          secure: true,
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
  await click(button('Send'));
  expect((document.getElementById('api-once-0') as HTMLInputElement).value).toBe('');
  await fill('api-once-0', 'invented-secret');
  await click(button('Send request'));
  expect(response()).toContain('HTTP 422');
  await click(labelled('Save as example'));
  await fill(
    document.querySelector<HTMLInputElement>('[aria-label="Request URL"]'),
    'https://shop.invalid/corrected',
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
  expect(response()).toContain('Pinned example / HTTP 422 to HTTP 201');
  expect(response()).toContain('invalid');
  expect(response()).toContain('saved');
  await click(labelled('Response history'));
  await click(menuItems().find((item) => item.textContent?.includes('422')));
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
      if (definition.request.auth === 'awsSigV4') {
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
  await click(button('Save all'));
  expect(saved).toBe(true);
  expect(JSON.stringify(calls)).not.toContain('invented-');
});
