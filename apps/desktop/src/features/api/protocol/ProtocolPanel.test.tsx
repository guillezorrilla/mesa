// @vitest-environment happy-dom
import type { ApiLibrary, ApiProtocol } from '@mesa/core/browser';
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

test('protocol clients reopen a schema query, preserve partial data and close each stream once', async () => {
  let library: ApiLibrary = {
    revision: 1,
    workspaces: [
      {
        id: 'w',
        name: 'Local',
        environments: [],
        collections: [{ id: 'c', name: 'Fleet', requests: [], variables: [], description: '' }],
      },
    ],
  };
  const query = 'query ship($id: ID!) { ship(id: $id) }';
  const { bridge } = fakeBridge({
    'api list': () => envelope(library),
    'api schema': () => envelope([{ name: 'ship', body: query, variables: { id: null } }]),
    'api save': (_, input) => {
      library = JSON.parse(input ?? '');
      return envelope(library);
    },
  });
  const follows = fakeFollows();
  const sent: string[] = [];
  const platform = fakePlatform({
    follow: {
      ...follows.host,
      write: async (_, line) => {
        sent.push(line);
      },
    },
  });
  const open = async () => {
    await renderWithMesa(<ApiStudioScreen projects={[]} onSession={() => {}} />, bridge, platform);
    await attached();
  };
  const field = (label: string) =>
    document.querySelector<HTMLTextAreaElement>(`textarea[aria-label="${label}"]`);
  const push = (...lines: object[]) =>
    act(async () => {
      for (const line of lines) follows.push(line);
    });
  const output = () => labelled('Protocol events')?.textContent;
  const create = async (kind: ApiProtocol['kind']) => {
    await click(labelled('Add request'));
    await fill(labelled('Name') as HTMLInputElement, `Ships ${kind}`);
    await choose(labelled('Request client'), kind);
    await click(button('Create'));
    await attached();
    await fill(labelled('Request URL') as HTMLInputElement, 'http://127.0.0.1:8000');
  };
  await open();
  await create('GraphQL');
  await click(tab('Schema'));
  const schema = '{"__schema":{}}';
  const picker = labelled('Schema file') as HTMLInputElement;
  const data = new DataTransfer();
  data.items.add(new File([schema], 'local.json', { type: 'application/json' }));
  await act(async () => {
    picker.files = data.files;
    picker.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await click(button('Use local.json'));
  expect(field('Local schema')?.value).toBe(schema);
  await click(button('Read query fields'));
  await click(button('Insert ship'));
  expect(field('Request body')?.value).toBe(query);
  await fill(field('GraphQL variables'), '{"id":42}');
  await click(button('Save all'));
  await open();
  expect(field('Request body')?.value).toBe(query);
  await click(button('Send'));
  await push(
    { type: 'ready' },
    { type: 'ready' },
    { type: 'graphql', data: { ship: 'Buoy' }, errors: [{ message: 'No speed' }] },
    { type: 'end', ok: true },
  );
  expect(sent).toHaveLength(1);
  expect(JSON.parse(sent[0] ?? '').request.client.variables).toBe('{"id":42}');
  expect(output()).toContain('Buoy');
  expect(output()).toContain('No speed');
  await click(button('Send'));
  await click(button('Cancel'));
  await push({ type: 'ready' }, { type: 'graphql', data: 'stale' });
  expect(sent).toHaveLength(1);
  expect(output()).toContain('Cancelled');
  expect(output()).not.toContain('stale');
  await create('SOAP');
  await click(button('Insert envelope'));
  expect(field('Request body')?.value).toContain('<s:Body>');
  await click(button('Send'));
  await push(
    { type: 'ready' },
    { type: 'soap', fault: true, xml: '<Fault/>' },
    { type: 'end', ok: true },
  );
  expect(output()).toContain('SOAP fault');
  await create('SSE');
  await click(button('Connect'));
  await push(
    { type: 'ready' },
    {
      type: 'event',
      name: 'ship',
      id: '7',
      sequence: 1,
      receivedAt: 1250,
      retryMs: 20,
      data: 'arrived',
      matches: true,
    },
  );
  expect(output()).toContain('arrived');
  expect(output()).toContain('00:00:01.250Z');
  await click(button('Disconnect'));
  await click(button('Use last received ID'));
  expect((labelled('Last event ID') as HTMLInputElement).value).toBe('7');
  await click(button('Connect'));
  await push({ type: 'ready' });
  expect(JSON.parse(sent.at(-1) ?? '').request.client.lastEventId).toBe('7');
  await click(labelled('Close Ships SSE'));
  expect(follows.calls.filter(([key]) => key === 'close')).toEqual([
    ['close', 'f1'],
    ['close', 'f2'],
    ['close', 'f3'],
    ['close', 'f4'],
    ['close', 'f5'],
  ]);
  await create('WebSocket');
  await fill(labelled('Request URL') as HTMLInputElement, 'ws://127.0.0.1:8000/ship');
  await fill(labelled('Expected text') as HTMLInputElement, 'dock');
  await fill(field('Request body'), 'hello');
  await click(button('Save all'));
  await open();
  expect((labelled('Expected text') as HTMLInputElement).value).toBe('dock');
  expect(field('Request body')?.value).toBe('hello');
  await click(button('Connect'));
  await push(
    { type: 'ready' },
    { type: 'connected' },
    { type: 'message', sequence: 1, direction: 'Sent', data: 'hello', matches: true },
  );
  await fill(labelled('Live message') as HTMLInputElement, 'where?');
  await click(button('Send message'));
  expect(JSON.parse(sent.at(-1) ?? '')).toEqual({ message: 'where?' });
  await push({
    type: 'message',
    sequence: 2,
    direction: 'Received',
    data: 'offshore',
    matches: false,
  });
  expect(output()).toContain('Expected text missing');
  await click(button('Disconnect'));
  expect(output()).toContain('Cancelled');
  await click(button('Connect'));
  expect(output()).not.toContain('offshore');
  await push({ type: 'ready' }, { type: 'end', ok: false, reason: 'WebSocket upgrade failed.' });
  expect(output()).toContain('WebSocket upgrade failed.');
  await create('gRPC');
  const contract =
    'syntax = "proto3"; service Ships { rpc List(Empty) returns (Empty); } message Empty {}';
  await fill(field('Protobuf contract'), contract);
  await fill(labelled('RPC method') as HTMLInputElement, 'Ships/List');
  await fill(field('Request body'), '{}');
  await click(button('Save all'));
  await open();
  expect(field('Protobuf contract')?.value).toBe(contract);
  expect(field('Protobuf contract')?.getAttribute('autocorrect')).toBe('off');
  expect((labelled('RPC method') as HTMLInputElement).getAttribute('autocapitalize')).toBe('off');
  await click(button('Send'));
  await push(
    { type: 'ready' },
    { type: 'message', sequence: 1, direction: 'Received', data: { ship: 'Buoy' }, matches: true },
  );
  expect(output()).toContain('Buoy');
  expect(JSON.parse(sent.at(-1) ?? '').request.client.method).toBe('Ships/List');
  await click(button('Cancel'));
  expect(output()).toContain('Cancelled');
  await click(button('Send'));
  await push({ type: 'ready' }, { type: 'end', ok: false, reason: 'gRPC NotFound (5).' });
  expect(output()).toContain('gRPC NotFound (5).');
  for (const [kind, url, label, value] of [
    ['Socket.IO', 'ws://127.0.0.1:8080', 'Event to emit', 'ship'],
    ['MQTT', 'mqtt://127.0.0.1:1883', 'MQTT topic', 'fleet/ships'],
  ] as const) {
    await create(kind);
    await fill(labelled('Request URL') as HTMLInputElement, url);
    await fill(labelled(label) as HTMLInputElement, value);
    await click(button('Save all'));
    await open();
    expect((labelled(label) as HTMLInputElement).value).toBe(value);
    await click(button('Connect'));
    await push({ type: 'ready' }, { type: 'connected' });
    expect(JSON.parse(sent.at(-1) ?? '').request.client.kind).toBe(kind);
    expect(labelled('Live message')).toBeTruthy();
    await click(button('Disconnect'));
    expect(output()).toContain('Cancelled');
  }
  expect(JSON.stringify(library)).not.toMatch(/arrived|offshore|where\?|Buoy/);
});
