// @vitest-environment happy-dom
import type { ApiRequest } from '@mesa/core/browser';
import { act, useState } from 'react';
import { assert, expect, test } from 'vitest';
import {
  button,
  click,
  fakeBridge,
  fill,
  focusBack,
  radio,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { RequestPanel } from './RequestPanel';
import type { VariableScope } from './variables/scope';

const request: ApiRequest = {
  id: 'r',
  folder: '',
  name: 'List ships',
  method: 'GET',
  url: 'https://example.invalid/ships?token={{ token }}',
  body: '',
  description: '',
  headers: [{ key: 'x-Api-Key', value: '{{apiKey}}', enabled: true, description: '' }],
  settings: {
    httpVersion: 'Auto',
    verifyTls: true,
    followRedirects: true,
    maxRedirects: 5,
    timeoutMs: 30000,
  },
};

async function editor(
  initial = request,
  { collection, environment }: Pick<VariableScope, 'collection' | 'environment'> = {
    collection: { name: 'Demo', variables: [] },
  },
) {
  let latest = initial;
  function Editor() {
    const [row, set] = useState(initial);
    return (
      <RequestPanel
        request={row}
        variables={[...collection.variables, ...(environment?.variables ?? [])]}
        scope={{ collection, environment, change: () => {}, jump: () => {} }}
        busy={false}
        onChange={(next) => {
          latest = next;
          set(next);
        }}
        askTests={() => {}}
        onSend={() => {
          throw Error('Unexpected send');
        }}
      />
    );
  }
  await renderWithMesa(<Editor />, fakeBridge().bridge);
  return () => latest;
}

test('imported API keys stay editable and URL warnings use normalized variable names', async () => {
  const current = await editor();
  await click(tab('Authorization'));
  expect(radio('API key')?.getAttribute('aria-checked')).toBe('true');
  await fill(document.querySelector<HTMLInputElement>('input[id$="variable"]'), 'shopKey');
  expect(current().headers).toEqual([{ ...request.headers[0], value: '{{shopKey}}' }]);
  await click(button('Send'));
  const labels = [...document.querySelectorAll('[role="dialog"] label')].map(
    (label) => label.textContent,
  );
  expect(labels).toEqual(['tokenUsed in the URL. Avoid sensitive values.', 'shopKey']);
  await editor({
    ...request,
    headers: [
      ...request.headers,
      { key: 'Authorization', value: 'Bearer {{token}}', enabled: true, description: '' },
    ],
  });
  await click(tab('Authorization'));
  expect(document.body.textContent).toContain('Custom authorization');
  expect(radio('No auth')?.getAttribute('aria-checked')).toBe('false');
});

test('blank overrides stay editable and require values at send time', async () => {
  const row = { key: 'token', value: 'default', enabled: true, description: '' };
  const collection = { name: 'Fleet', variables: [row, { ...row, key: 'apiKey' }] };
  const environment = {
    name: 'Stage',
    variables: [
      row,
      { ...row, value: '' },
      { ...row, enabled: false },
      { ...row, key: 'apiKey', value: '  ' },
    ],
  };
  await editor(request, { collection, environment });
  const inspect = document.querySelector<HTMLButtonElement>('button[aria-label="Inspect token"]');
  assert(inspect);
  expect(inspect.classList.contains('text-state-failed')).toBe(true);
  await click(inspect);
  expect(document.querySelector('input[aria-label="Value for token"]')).toBeTruthy();
  expect(document.body.textContent).toContain('Required at send');
  expect(document.body.textContent).toContain('Overridden');
  expect(document.body.textContent).not.toContain('In use');
  await click(inspect);
  await focusBack();
  await click(button('Send'));
  expect(document.querySelectorAll('[role="dialog"] label')).toHaveLength(2);
  await fill('api-once-0', 'demo');
  await fill('api-once-1', ' ');
  expect(button('Send request')?.disabled).toBe(true);
  await fill('api-once-1', 'other');
  expect(button('Send request')?.disabled).toBe(false);
});

test('an invalid connection limit restores the original value on blur instead of its valid prefix', async () => {
  const current = await editor();
  await click(tab('Settings'));
  const timeout = document.querySelector<HTMLInputElement>('input[id$="timeout"]');
  assert(timeout);
  await act(async () => timeout.focus());
  await fill(timeout, '12000');
  await fill(timeout, '120001');
  expect(timeout.getAttribute('aria-invalid')).toBe('true');
  await act(async () => timeout.blur());
  expect(current().settings.timeoutMs).toBe(30000);
  expect(timeout.value).toBe('30000');
  await act(async () => timeout.focus());
  await fill(timeout, '120000');
  await act(async () => timeout.blur());
  expect(current().settings.timeoutMs).toBe(120000);
});
