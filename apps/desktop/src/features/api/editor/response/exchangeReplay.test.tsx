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
  await renderWithMesa(<ApiStudioScreen projects={[]} onSession={() => {}} />, bridge);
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
