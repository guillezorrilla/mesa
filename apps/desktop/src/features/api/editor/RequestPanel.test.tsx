// @vitest-environment happy-dom
import type { ApiPreset, ApiRequest } from '@mesa/core/browser';
import { act, useState } from 'react';
import { assert, expect, test } from 'vitest';
import {
  attached,
  authType,
  button,
  choose,
  click,
  envelope,
  fakeBridge,
  fill,
  focusBack,
  labelled,
  menuItems,
  press,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { fakePlatform } from '@/lib/testing/fakePlatform';
import { RequestPanel } from './RequestPanel';
import { useTypedStore } from './send/useTypedAuth';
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
    collection: { id: 'c', name: 'Demo', variables: [] },
  },
  fake = fakeBridge(),
  platform = fakePlatform(),
) {
  let latest = initial;
  function Editor() {
    const [presets, save] = useState<ApiPreset[]>([]);
    const [row, set] = useState(initial);
    const typedStore = useTypedStore();
    return (
      <RequestPanel
        request={row}
        typedStore={typedStore}
        presets={presets}
        savePreset={(preset) => save([...presets, preset])}
        variables={[...collection.variables, ...(environment?.variables ?? [])]}
        scope={{ collection, environment, change: () => {}, jump: () => {} }}
        busy={false}
        onChange={(next) => {
          latest = next;
          set(next);
        }}
        onSend={() => {
          throw Error('Unexpected send');
        }}
      />
    );
  }
  await renderWithMesa(<Editor />, fake.bridge, platform);
  return () => latest;
}

test('imported API keys stay editable and URL warnings use normalized variable names', async () => {
  const current = await editor();
  await click(tab('Authorization'));
  expect(authType()?.value).toBe('key');
  await click(button('Advanced configuration'));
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
  expect(authType()?.value).toBe('custom');
});

test('blank overrides stay editable and require values at send time', async () => {
  const row = { key: 'token', value: 'default', enabled: true, description: '' };
  const collection = { id: 'c', name: 'Fleet', variables: [row, { ...row, key: 'apiKey' }] };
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
  expect(current().settings.timeoutMs).toBe(30000);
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

test('request editor composes and exports one draft without sending', async () => {
  const exports: string[] = [];
  const fake = fakeBridge({
    'api snippet': (_, input) => {
      exports.push(input ?? '');
      return envelope({ snippet: 'redacted {{body}}', notes: ['Review headers'] });
    },
  });
  const vars = ['api-host', 'api-path'].map((key) => ({
    key,
    value: 'private',
    enabled: true,
    description: '',
  }));
  const platform = fakePlatform();
  const url = '{{api-host}}{{api-path}}?t%61g=a%20b&tag=&flag&token={{token}}#here';
  const current = await editor(
    {
      ...request,
      url,
      body: '{"id":9007199254740993,"id":{{order-id}}}',
      headers: [{ key: 'X-Trace', value: 'private', enabled: false, description: 'disabled' }],
    },
    { collection: { id: 'c', name: 'Demo', variables: vars } },
    fake,
    platform,
  );
  const field = (name: string) =>
    document.querySelector<HTMLInputElement>(`[aria-label="${name}"]`);
  await click(labelled('HTTP method'));
  const method = field('New HTTP method');
  await fill(method, 'PROPFIND');
  await press(method, 'Enter');
  await focusBack();
  expect(current().method).toBe('PROPFIND');
  const address = field('Request URL');
  await fill(address, '{{api-host}}{{api-');
  await press(address, 'ArrowDown');
  await press(address, 'Tab');
  expect(current().url).toBe('{{api-host}}{{api-path}}');
  await fill(address, '{{api-');
  await press(address, 'Escape');
  expect(address?.getAttribute('aria-expanded')).toBe('false');
  await fill(address, url);
  await fill(field('Description 1'), 'first');
  await fill(field('Description 2'), 'second');
  await click(labelled('Enable tag 1'));
  expect(current().url).toBe(url.replace('t%61g=a%20b&', ''));
  await fill(address, current().url.replace('tag=', 'tag=b%2Bc'));
  expect(field('Value 2')?.value).toBe('b+c');
  await click(button('Bulk Edit'));
  const bulk = field('Edit query params');
  expect(bulk?.value).toContain('#t%61g=a%20b\ntag=b%2Bc');
  await fill(bulk, '#t%61g=a%20b\ntag=\nflag\ntoken={{token}}');
  await click(button('Apply'));
  expect(document.activeElement).toBe(button('Bulk Edit'));
  await click(labelled('Enable tag 1'));
  expect(current().url).toBe(url);
  expect(field('Description 2')?.value).toBe('second');
  await fill(field('Value 1'), 'one + two');
  expect(current().url).toBe(url.replace('a%20b', 'one+%2B+two'));
  await click(tab('Headers'));
  const preset = async (name: string) => {
    await click(button('Presets'));
    await click(menuItems().find((item) => item.textContent === name));
    await focusBack();
  };
  await preset('No cache');
  expect(current().headers[1]?.value).toBe('no-cache');
  await preset('Save current as preset');
  await fill(field('Preset name'), 'Mine');
  await click(button('Save preset'));
  await click(labelled('Remove Cache-Control 2'));
  await preset('Mine');
  expect(current().headers[1]?.value).toBe('no-cache');
  expect(current().headers[0]?.enabled).toBe(false);
  await click(tab('Body'));
  await click(button('Beautify'));
  const formatted = '{\n  "id": 9007199254740993,\n  "id": {{order-id}}\n}';
  expect(current().body).toBe(formatted);
  const [numbers, drawn] = document.querySelectorAll('[data-slot="code-field"] pre');
  expect(numbers?.textContent).toBe('1\n2\n3\n4');
  expect(drawn?.textContent).toBe(formatted);
  await click(tab('Headers'));
  await click(
    [...document.querySelectorAll('button')].find((item) => item.textContent?.endsWith('hidden')),
  );
  expect(document.body.textContent).toContain('application/json');
  await fill(field('Key 3'), 'content-type');
  await fill(field('Value 3'), 'application/custom');
  expect(document.body.textContent).toContain('Overridden');
  await click(labelled('Remove content-type 3'));
  await click(tab('Body'));
  await click(labelled('x-www-form-urlencoded'));
  await fill(field('Key 1'), 'tag');
  await fill(field('Value 1'), 'a+b');
  await click(labelled('form-data'));
  await fill(field('Key 1'), 'image');
  async function pick(label: string, name: string) {
    const input = field(label);
    assert(input);
    Object.defineProperty(input, 'files', {
      configurable: true,
      value: [new File(['sample'], name)],
    });
    await act(async () => {
      input.dispatchEvent(new Event('change', { bubbles: true }));
    });
  }
  await choose(labelled('Field type 1'), 'file');
  await pick('File 1', 'photo.bin');
  await click(labelled('binary'));
  expect(button('Send')?.disabled).toBe(true);
  await pick('Binary body', 'data.bin');
  await click(labelled('GraphQL'));
  await fill(field('Query'), 'query { shop { id } }');
  // WebKit curls quotes typed where spelling is checked, which breaks the JSON.
  expect(field('Query')?.getAttribute('spellcheck')).toBe('false');
  expect(field('Variables')?.getAttribute('spellcheck')).toBe('false');
  await fill(field('Variables'), '{"id":9007199254740993}');
  expect(current().body).toContain('"variables":{"id":9007199254740993}');
  await click(labelled('none'));
  expect(current().body).toBe('');
  await click(tab('Params'));
  await click(tab('Body'));
  await click(labelled('binary'));
  expect(document.body.textContent).toContain('data.bin (6 bytes)');
  await click(labelled('form-data'));
  expect(document.body.textContent).toContain('photo.bin (6 bytes)');
  await click(labelled('x-www-form-urlencoded'));
  expect(current().body).toBe('tag=a%2Bb');
  await click(labelled('raw'));
  expect(current().body).toBe(formatted);
  await click(labelled('Code snippet'));
  await act(() => new Promise<void>((done) => setTimeout(done, 160)));
  await click(labelled('Download snippet'));
  expect(platform.saved).toEqual([['request.sh', 'redacted {{body}}']]);
  expect(document.body.textContent).toContain('Saved request.sh to Downloads');
  await choose(labelled('Language'), 'fetch');
  expect(button('Copy')).toBeUndefined();
  await act(() => new Promise<void>((done) => setTimeout(done, 160)));
  await click(button('Copy'));
  await attached();
  expect(exports.map((input) => JSON.parse(input).language)).toEqual(['curl', 'fetch']);
  expect(exports.join('')).not.toMatch(/private|9007199254740993|photo.bin|data.bin/);
  expect(fake.calls.some((args) => args.includes('send'))).toBe(false);
  expect(document.querySelector('[data-testid="api-send-once"]')).toBeNull();
});

test('changing the resolved origin drops URL and header credentials while keeping host and port', async () => {
  await editor({ ...request, url: '{{base}}:{{port}}/orders?token={{token}}' });
  await click(button('Send'));
  const value = (index: number) =>
    document.querySelector<HTMLInputElement>(`#api-once-${index}`)?.value;
  await fill('api-once-0', 'https://one.invalid');
  await fill('api-once-1', '8443');
  await fill('api-once-2', 'invented-query');
  await fill('api-once-3', 'invented-key');
  expect(button('Send request')?.disabled).toBe(false);
  await fill('api-once-0', 'https://two.invalid');
  expect(value(1)).toBe('8443');
  expect(value(2)).toBe('');
  expect(value(3)).toBe('');
  expect(button('Send request')?.disabled).toBe(true);
  await fill('api-once-2', 'fresh-query');
  await fill('api-once-3', 'fresh-key');
  expect(button('Send request')?.disabled).toBe(false);
});
