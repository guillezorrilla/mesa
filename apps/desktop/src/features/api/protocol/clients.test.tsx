// @vitest-environment happy-dom
import type { ApiPair, ApiProtocol, ApiRequest } from '@mesa/core/browser';
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import {
  attached,
  button,
  choose,
  chooseAuth,
  click,
  fakeBridge,
  fakeFollows,
  fakePlatform,
  fill,
  labelled,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { useTypedStore } from '../editor/send/useTypedStore';
import { initialSettings } from '../editor/settings';
import { tableQuery } from './client';
import { ProtocolPanel } from './ProtocolPanel';

let current: ApiRequest;
function Panel({ start }: { start: ApiRequest }) {
  const [request, setRequest] = useState(start);
  const typedStore = useTypedStore();
  current = request;
  const collection = { id: 'c', name: 'Port', description: '', variables: [], requests: [request] };
  return request.client ? (
    <ProtocolPanel
      request={request}
      collection={collection}
      client={request.client}
      variables={[] satisfies ApiPair[]}
      typedStore={typedStore}
      onChange={setRequest}
    />
  ) : null;
}

async function panel(client: ApiProtocol, url: string, part: Partial<ApiRequest> = {}) {
  const follows = fakeFollows();
  const sent: string[] = [];
  const start: ApiRequest = {
    id: 'r',
    name: 'Ships',
    folder: '',
    description: '',
    method: 'POST',
    url,
    headers: [],
    body: '',
    settings: initialSettings,
    client,
    ...part,
  };
  await renderWithMesa(
    <Panel start={start} />,
    fakeBridge({}).bridge,
    fakePlatform({ follow: { ...follows.host, write: async (_, line) => void sent.push(line) } }),
  );
  await attached();
  const push = (...lines: object[]) =>
    act(async () => {
      for (const line of lines) follows.push(line);
    });
  return { push, last: () => JSON.parse(sent.at(-1) ?? 'null') };
}
test('a listed table is read by its own name, with its schema on PostgreSQL', () => {
  expect(tableQuery('postgres://127.0.0.1/port', 'public.ship')).toBe(
    'SELECT * FROM "public"."ship"',
  );
  expect(tableQuery('sqlite:/tmp/port.db', 'a."b')).toBe('SELECT * FROM "a.""b"');
});

const text = () => document.body.textContent ?? '';

test('a database is asked for its tables, then one becomes the query whose rows show', async () => {
  const s = await panel({ kind: 'Data', limit: 100 }, 'sqlite:/tmp/port.db');
  await click(button('List tables'));
  await s.push({ type: 'ready' });
  expect(s.last()).toMatchObject({ describe: true });
  // A file is confirmed as a whole, before anything opens it.
  await s.push({ type: 'end', ok: false, reason: 'confirm_origin' });
  expect(text()).toContain('Mesa opens this file for reading.');
  await click(button('Send request'));
  await s.push({ type: 'ready' });
  expect(s.last()).toMatchObject({
    describe: true,
    connection: { origin: 'sqlite:/tmp/port.db' },
  });
  await s.push(
    { type: 'tables', tables: [{ name: 'ship', columns: [{ name: 'id', type: 'INTEGER' }] }] },
    { type: 'end', ok: true },
  );
  await click(labelled('Use ship'));
  expect(current.body).toBe('SELECT * FROM "ship"');
  await click(button('Send'));
  await s.push(
    { type: 'ready' },
    { type: 'rows', columns: ['id', 'name'], rows: [[7, null]], truncated: true, changed: null },
    { type: 'end', ok: true },
  );
  expect(s.last()).toMatchObject({ describe: false });
  expect(text()).toContain('1 row, and more were left out');
  expect(text()).toContain('NULL');
  // The file is what a collection run takes as its dataset.
  await click(button('Save rows'));
  expect(text()).toContain('rows.json');
});

test('a streamed model reply grows in place, and a stdio server names the command it starts', async () => {
  const ai = await panel(
    { kind: 'AI', provider: 'OpenAI', model: 'tiny' },
    'http://127.0.0.1:4300/v1/chat/completions',
    { body: 'Say hello' },
  );
  await choose(labelled('Model reply'), 'stream');
  await fill(labelled('Most output tokens') as HTMLInputElement, '64');
  await click(button('Send'));
  await ai.push({ type: 'ready' }, { type: 'delta', text: 'Hel' }, { type: 'delta', text: 'lo' });
  expect(ai.last().request.client).toMatchObject({ stream: true, maxTokens: 64 });
  expect(text()).toContain('Hello');
  await ai.push(
    { type: 'ai', text: 'Hello', model: 'tiny', usage: { input: 3, output: 1 } },
    { type: 'end', ok: true },
  );
  expect(text().split('Hello')).toHaveLength(2);
});

test('an MCP server on stdio takes an environment and is confirmed by its command', async () => {
  const s = await panel({ kind: 'MCP', method: 'tools/list' }, 'stdio:/opt/port-server --quiet');
  expect(tab('Environment')).toBeTruthy();
  await click(tab('Settings'));
  expect(text()).not.toContain('Private CA');
  await click(button('Send'));
  await s.push({ type: 'ready' }, { type: 'end', ok: false, reason: 'confirm_origin' });
  expect(text()).toContain('Mesa starts this command on this Mac');
  expect(text()).toContain('stdio:/opt/port-server --quiet');
});

test('a broker sign-in is asked at the send and never saved', async () => {
  const s = await panel(
    { kind: 'MQTT', topic: 'port', expected: '' },
    'mqtts://broker.example:8883',
  );
  await click(tab('Authorization'));
  await chooseAuth('basic');
  await click(button('Connect'));
  const [user, password] = document.querySelectorAll<HTMLInputElement>('[role=dialog] input');
  await fill(user ?? null, 'ada');
  await fill(password ?? null, 'invented-secret');
  await click(button('Send request'));
  await s.push({ type: 'ready' });
  expect(s.last().connection).toMatchObject({
    origin: 'mqtts://broker.example:8883',
    credentials: { username: 'ada', password: 'invented-secret' },
  });
  expect(JSON.stringify(current)).not.toContain('invented-secret');
});
