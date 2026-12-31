// @vitest-environment happy-dom
import type { ApiLibrary, ApiRequest } from '@mesa/core/browser';
import { act } from 'react';
import { expect, test } from 'vitest';
import {
  attached,
  button,
  choose,
  click,
  envelope,
  fakeBridge,
  fakeFollows,
  fakePlatform,
  fill,
  labelled,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { ApiStudioScreen } from '../ApiStudioScreen';
import { initialSettings } from '../editor/settings';

const ship: ApiRequest = {
  id: 'r',
  name: 'Ship',
  folder: '',
  description: '',
  method: 'GET',
  url: 'https://api.example/ships/7',
  headers: [],
  body: '',
  settings: initialSettings,
};
const library = (request: ApiRequest): ApiLibrary => ({
  revision: 1,
  workspaces: [
    {
      id: 'w',
      name: 'Local',
      environments: [],
      view: { current: 'r', tabs: ['r'] },
      collections: [
        { id: 'c', name: 'Fleet', description: '', variables: [], requests: [request] },
      ],
    },
  ],
});

async function studio(request: ApiRequest, answers: Parameters<typeof fakeBridge>[0] = {}) {
  let saved = library(request);
  const { bridge, calls } = fakeBridge({
    'api list': () => envelope(saved),
    'api save': (_, input) => {
      saved = JSON.parse(input ?? '');
      return envelope(saved);
    },
    ...answers,
  });
  const follows = fakeFollows();
  const sent: string[] = [];
  const platform = fakePlatform({
    follow: { ...follows.host, write: async (_, line) => void sent.push(line) },
  });
  await renderWithMesa(
    <ApiStudioScreen projects={[]} sessions={[]} onFile={() => {}} onSession={() => {}} />,
    bridge,
    platform,
  );
  await attached();
  const push = (...lines: object[]) =>
    act(async () => {
      for (const line of lines) follows.push(line);
    });
  const last = () => JSON.parse(sent.at(-1) ?? 'null');
  return { calls, follows, push, last, saved: () => saved };
}
const dialog = () => document.querySelector('[role="dialog"]')?.textContent ?? '';
const named = (label: string) =>
  [...document.querySelectorAll('label')]
    .find((item) => item.textContent === label)
    ?.querySelector('input') ?? null;

test('a saved response becomes an example the mock server answers with until it is stopped', async () => {
  const s = await studio(ship, {
    'api send': () =>
      envelope({
        status: 200,
        reasonPhrase: 'OK',
        elapsedMs: 4,
        bytes: 14,
        headers: [
          { key: 'content-type', value: 'application/json', enabled: true, description: '' },
          { key: 'set-cookie', value: 'sid=[redacted]', enabled: true, description: '' },
        ],
        body: '{"name":"Ada"}',
      }),
  });
  await click(button('Send'));
  await click(labelled('Save as example'));
  expect(labelled('Example saved')).toBeTruthy();
  await click(tab('Docs'));
  await fill(labelled('Example name 1') as HTMLInputElement, 'Found');
  await click(button('Save all'));
  const [example] = s.saved().workspaces[0]?.collections[0]?.requests[0]?.examples ?? [];
  expect(example).toMatchObject({ name: 'Found', status: 200, responseBody: '{"name":"Ada"}' });
  expect(example?.responseHeaders?.map((row) => row.key)).toEqual(['content-type']);

  await click(button('Mock server'));
  await choose(selectOf('Answer with'), 'status');
  await fill(named('Delay (ms)'), '20');
  await click(button('Start mock server'));
  await s.push({ type: 'ready' }, { type: 'listening', url: 'http://127.0.0.1:4100' });
  expect(s.last()).toMatchObject({ port: 0, condition: { delayMs: 20, status: 503 } });
  expect(s.last().requests).toHaveLength(1);
  await s.push({
    type: 'call',
    sequence: 1,
    receivedAt: 1,
    method: 'GET',
    path: '/ships/7',
    example: 'Found',
    status: 503,
  });
  expect(dialog()).toContain('http://127.0.0.1:4100');
  expect(dialog()).toContain('GET /ships/7503Found');
  await choose(selectOf('Answer with'), 'disconnect');
  await click(button('Apply conditions'));
  expect(s.last()).toEqual({ condition: { delayMs: 20, disconnect: true } });
  await s.push({ type: 'refused', reason: 'Use a shorter delay.' });
  expect(dialog()).toContain('Use a shorter delay.');

  // It runs on while the dialog is closed, and shows its state when opened again.
  await click(button('Close'));
  await click(button('Mock on'));
  expect(selectOf('Answer with')?.value).toBe('disconnect');
  await click(button('Stop'));
  expect(s.follows.calls.filter(([name]) => name === 'close')).toHaveLength(1);
  expect(button('Start mock server')).toBeTruthy();
});

function selectOf(label: string) {
  return (
    [...document.querySelectorAll('label')]
      .find((item) => item.textContent?.startsWith(label))
      ?.querySelector('select') ?? undefined
  );
}

test('a handler command starts a mock without saved examples', async () => {
  const s = await studio(ship);
  await click(button('Mock server'));
  expect(dialog()).toContain('No saved examples in this workspace.');
  expect(button('Start mock server')?.disabled).toBe(true);
  const command = document.querySelector<HTMLInputElement>('[placeholder^="node "]');
  await fill(command, 'node handler.mjs');
  await click(button('Start mock server'));
  await s.push({ type: 'ready' }, { type: 'listening', url: 'http://127.0.0.1:4100' });
  expect(s.last()).toMatchObject({ requests: [], handler: 'node handler.mjs' });
  const call = { type: 'call', sequence: 1, receivedAt: 1, method: 'GET', path: '/tides' };
  await s.push({ ...call, example: null, handler: true, status: 201 });
  expect(dialog()).toContain('GET /tides201Handler');
});

test('a capture passes the approved origin on and keeps its calls as a collection', async () => {
  const s = await studio(ship);
  await click(button('Capture traffic'));
  await fill(named('Approved origin'), 'https://api.example');
  await fill(named('Stop after (minutes)'), '5');
  await click(button('Approve and start'));
  await s.push({ type: 'ready' }, { type: 'listening', url: 'http://127.0.0.1:4200' });
  expect(s.last()).toEqual({ origin: 'https://api.example', minutes: 5, port: 0 });
  await s.push(
    { type: 'exchange', status: 201, request: { ...ship, id: 'x', name: 'POST /ships' } },
    { type: 'outside', method: 'GET' },
  );
  expect(dialog()).toContain('Not the approved origin');
  // The time ran out by itself.
  await s.push({ type: 'end', ok: true });
  await click(button('Add 1 to a new collection'));
  await click(button('Capture traffic'));
  await click(button('Add 1 to a new collection'));
  await click(button('Save all'));
  // The same call twice is two requests, as a library with a repeated ID cannot be saved.
  const added = s.saved().workspaces[0]?.collections.slice(1) ?? [];
  expect(added.map((c) => [c.name, c.requests[0]?.name])).toEqual([
    ['Captured from api.example', 'POST /ships'],
    ['Captured from api.example', 'POST /ships'],
  ]);
  expect(new Set(added.map((c) => c.requests[0]?.id)).size).toBe(2);
});

test('a long capture is saved whole', async () => {
  const s = await studio(ship);
  await click(button('Capture traffic'));
  await fill(named('Approved origin'), 'https://api.example');
  await click(button('Approve and start'));
  await s.push({ type: 'ready' }, { type: 'listening', url: 'http://127.0.0.1:4200' });
  const calls = Array.from({ length: 501 }, (_, i) => ({
    type: 'exchange',
    status: 200,
    request: { ...ship, id: `x${i}`, name: `GET /ships/${i}` },
  }));
  await s.push(...calls);
  expect(document.querySelectorAll('[aria-label="Captured calls"] tbody tr')).toHaveLength(500);
  expect(button('Add 501 to a new collection')).toBeTruthy();
});

test('kept cookies nobody can read are given up on request', async () => {
  let broken = true;
  await studio(ship, {
    'api jar': (_, input) => {
      if (JSON.parse(input ?? '').action === 'clearCookies') broken = false;
      return broken
        ? { ok: false, error: { code: 'internal', message: 'Cannot unlock the kept cookies.' } }
        : envelope({ cookies: [], certificates: [] });
    },
  });
  await click(button('Cookies and certificates'));
  expect(dialog()).toContain('Cannot unlock the kept cookies.');
  await click(button('Start over'));
  expect(dialog()).toContain('None yet.');
});

test('kept cookies are listed without a value, and a kept certificate needs no path at send', async () => {
  let jar = {
    cookies: [{ host: 'api.example', key: 'sid', path: '/', secure: true, expires: null }],
    certificates: [{ origin: 'https://api.example', privateCa: '/tmp/ca.pem' }],
  };
  const actions: unknown[] = [];
  const s = await studio(
    { ...ship, settings: { ...initialSettings, privateCa: true, cookies: true } },
    {
      'api jar': (_, input) => {
        const action = JSON.parse(input ?? '');
        actions.push(action);
        if (action.action === 'removeCookie') jar = { ...jar, cookies: [] };
        return envelope(jar);
      },
      'api send': (_, input) => {
        actions.push(JSON.parse(input ?? '').jar);
        return envelope({ status: 204, elapsedMs: 1, bytes: 0, headers: [], body: '' });
      },
    },
  );
  await click(button('Cookies and certificates'));
  expect(dialog()).toContain('api.example/, HTTPS only, until cleared');
  await click(labelled('Remove cookie sid'));
  expect(actions.at(-1)).toEqual({
    workspace: 'w',
    action: 'removeCookie',
    host: 'api.example',
    path: '/',
    key: 'sid',
  });
  expect(dialog()).toContain('None yet.');
  await click(button('Close'));
  await click(button('Send'));
  expect(document.getElementById('connection-privateCa')?.getAttribute('placeholder')).toBe(
    'Kept for this origin',
  );
  await click(button('Send request'));
  expect(actions.at(-1)).toBe('w');
  expect(s.calls.length).toBeGreaterThan(0);
});

test('a response filter shows the matches and says when a query is wrong', async () => {
  await studio(ship, {
    'api send': () =>
      envelope({ status: 200, elapsedMs: 1, bytes: 9, headers: [], body: '{"id":[7]}' }),
    'api filter': (_, input) => {
      const { query, body } = JSON.parse(input ?? '');
      expect(body).toBe('{"id":[7]}');
      return query === '$.id[*]'
        ? envelope({ kind: 'JSONPath', count: 1, matches: ['7'] })
        : { ok: false, error: { code: 'usage', message: 'Check the JSONPath.' } };
    },
  });
  await click(button('Send'));
  await click(labelled('Filter response'));
  const field = () =>
    document.querySelector<HTMLInputElement>('input[aria-label="Filter response"]');
  await fill(field(), '$.id[*]');
  await click(button('Filter'));
  const response = () => document.querySelector('section[aria-label="Response"]')?.textContent;
  expect(response()).toContain('1 match for JSONPath');
  await fill(field(), '$[');
  await click(button('Filter'));
  expect(response()).toContain('Check the JSONPath.');
});

test('a collection with a captured page saves a browser test for it', async () => {
  const seen = (name: string, type: string) => ({
    ...ship,
    examples: [
      {
        id: 'e',
        name,
        method: 'GET',
        url: ship.url,
        status: 200,
        responseHeaders: [{ key: 'Content-Type', value: type, enabled: true, description: '' }],
      },
    ],
  });
  const asked: string[] = [];
  const answers = {
    'api browser-test': (_: unknown, input?: string) => {
      asked.push(JSON.parse(input ?? '').id);
      return envelope({ code: '// test', pages: 1, calls: 0 });
    },
  };
  await studio(seen('Page', 'text/html; charset=utf-8'), answers);
  await click(document.querySelector<HTMLElement>('[aria-label="Open Fleet"]') ?? button('Fleet'));
  await click(button('Save browser test'));
  expect(asked).toEqual(['c']);
  expect(document.body.textContent).toContain('mesa-browser.spec.ts');
});
