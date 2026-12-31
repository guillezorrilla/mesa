// @vitest-environment happy-dom
import type { ApiLibrary, ApiProtocol, ApiRequest } from '@mesa/core/browser';
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import { KeptScreen } from '@/components/layout/KeptScreen';
import {
  attached,
  authType,
  authTypes,
  button,
  choose,
  chooseAuth,
  click,
  envelope,
  fakeBridge,
  fakeFollows,
  fakePlatform,
  fill,
  labelled,
  menuItems,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { ApiStudioScreen } from '../ApiStudioScreen';
import { useTypedStore } from '../editor/send/useTypedStore';
import { initialSettings } from '../editor/settings';
import { ProtocolPanel } from './ProtocolPanel';

function protocolHost() {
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
  const push = (...lines: object[]) =>
    act(async () => {
      for (const line of lines) follows.push(line);
    });
  return { follows, sent, platform, push };
}

test('protocol clients reopen a schema query, preserve partial data and close each stream once', async () => {
  let library: ApiLibrary = {
    revision: 1,
    workspaces: [
      {
        id: 'w',
        name: 'Local',
        environments: [],
        collections: [
          {
            id: 'c',
            name: 'Fleet',
            requests: [],
            variables: [],
            description: '',
            authorization: {
              '': {
                key: 'Authorization',
                value: 'Bearer {{token}}',
                enabled: true,
                description: '',
              },
            },
          },
        ],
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
  const { follows, sent, platform, push } = protocolHost();
  const open = async () => {
    await renderWithMesa(
      <ApiStudioScreen projects={[]} sessions={[]} onFile={() => {}} onSession={() => {}} />,
      bridge,
      platform,
    );
    await attached();
  };
  const field = (label: string) =>
    document.querySelector<HTMLTextAreaElement>(`textarea[aria-label="${label}"]`);
  const output = () => labelled('Protocol events')?.textContent;
  const create = async (kind: ApiProtocol['kind']) => {
    await click(button('New'));
    await click(menuItems().find((item) => item.textContent === 'New protocol request'));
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
  await click(button('Read operations'));
  await click(button('Insert ship'));
  expect(field('Request body')?.value).toBe(query);
  await fill(field('GraphQL variables'), '{"id":42}');
  await click(button('Save all'));
  await open();
  expect(field('Request body')?.value).toBe(query);
  await click(tab('Authorization'));
  const types = (await authTypes()).map((each) => each.value);
  await click(authType());
  expect(types).toEqual(['inherit', 'key', 'bearer', 'encoded', 'signed', 'none']);
  await chooseAuth('inherit');
  await click(button('Send'));
  await fill('api-once-0', 'fixture-only');
  await click(button('Send request'));
  await push(
    { type: 'ready' },
    { type: 'ready' },
    { type: 'graphql', data: { ship: 'Buoy' }, errors: [{ message: 'No speed' }] },
    { type: 'end', ok: true },
  );
  expect(sent).toHaveLength(1);
  expect(JSON.parse(sent[0] ?? '').request.client.variables).toBe('{"id":42}');
  expect(output()).toContain('Buoy');
  expect(JSON.parse(sent[0] ?? '')).toMatchObject({
    request: { auth: 'inherit' },
    authorization: { '': { value: 'Bearer {{token}}' } },
    once: [{ key: 'token', value: 'fixture-only' }],
    connection: { origin: 'http://127.0.0.1:8000' },
  });
  expect(output()).toContain('No speed');
  await chooseAuth('none');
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
  await click(button('Close tab'));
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
    receivedAt: 1250,
    matches: false,
  });
  await push({
    type: 'message',
    sequence: 3,
    direction: 'Received',
    binaryBytes: 15,
    data: 'invented-binary',
    matches: false,
  });
  expect(output()).toContain('Binary (15 bytes)');
  expect(output()).not.toContain('invented-binary');
  expect(output()).toContain('Expected text missing');
  expect(output()).toContain('00:00:01.250Z');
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
    if (kind === 'MQTT') {
      await choose(labelled('MQTT delivery'), '1');
      await choose(labelled('Broker storage'), 'retain');
    }
    await click(button('Save all'));
    await open();
    expect((labelled(label) as HTMLInputElement).value).toBe(value);
    await click(button('Connect'));
    await push({ type: 'ready' });
    if (kind === 'MQTT') {
      expect(JSON.parse(sent.at(-1) ?? '').request.client).toMatchObject({ qos: 1, retain: true });
      await push({
        type: 'message',
        sequence: 1,
        direction: 'Received',
        matches: true,
        data: 'retained',
      });
      expect(output()).toContain('retained');
      expect(labelled('Live message')).toBeUndefined();
    }
    await push({ type: 'connected' });
    expect(JSON.parse(sent.at(-1) ?? '').request.client.kind).toBe(kind);
    expect(labelled('Live message')).toBeTruthy();
    if (kind === 'MQTT') {
      await fill(labelled('Live message') as HTMLInputElement, 'publish');
      await click(button('Send message'));
      expect(JSON.parse(sent.at(-1) ?? '')).toEqual({ message: 'publish' });
      await push(
        { type: 'message', sequence: 2, direction: 'Sent', data: 'publish', matches: true, qos: 1 },
        { type: 'message', sequence: 3, direction: 'Received', data: 'publish', matches: true },
      );
      expect(button('Send message')?.disabled).toBe(true);
      expect(output()).toContain('Waiting for broker acknowledgement');
      await push({ type: 'puback', messageSequence: 2 });
      expect(output()).toContain('Broker acknowledged #2');
      expect(button('Send message')?.disabled).toBe(false);
      await fill(labelled('Live message') as HTMLInputElement, 'another');
      await click(button('Send message'));
    }
    await click(button('Disconnect'));
    expect(output()).toContain('Cancelled');
    if (kind === 'MQTT') {
      expect(output()).toContain('Publish unconfirmed');
      await fill(field('Request body'), 'on connect');
      await click(button('Connect'));
      await push({ type: 'ready' });
      await click(button('Disconnect'));
      expect(output()).toContain('Publish unconfirmed');

      await click(button('Connect'));
      await push({ type: 'ready' }, { type: 'end', ok: false, reason: 'Subscription refused' });
      expect(output()).toContain('Subscription refused');
      expect(output()).not.toContain('Publish unconfirmed');

      await click(button('Connect'));
      await push({ type: 'ready' }, { type: 'end', ok: false, reason: 'lost' });
      expect(output()).toContain('Publish unconfirmed');
    }
  }
  await create('Kafka');
  await fill(labelled('Request URL') as HTMLInputElement, 'kafka://127.0.0.1:9092');
  await fill(labelled('Kafka topic') as HTMLInputElement, 'fleet');
  await fill(labelled('Start offset') as HTMLInputElement, '9007199254740993');
  await click(button('Save all'));
  await open();
  await click(button('Consume'));
  await push(
    { type: 'ready' },
    { type: 'connected' },
    {
      type: 'message',
      sequence: 1,
      direction: 'Received',
      offset: '9007199254740993',
      data: 'offshore',
      matches: false,
    },
  );
  expect(JSON.parse(sent.at(-1) ?? '').request.client).toMatchObject({
    topic: 'fleet',
    operation: 'Consume',
    offset: '9007199254740993',
  });
  expect(output()).toContain('Offset 9007199254740993');
  expect(output()).toContain('Expected text missing');
  expect(labelled('Live message')).toBeUndefined();
  await click(button('Cancel'));
  await choose(labelled('Kafka operation'), 'Produce');
  await fill(field('Kafka record'), '{"port":"dock"}');
  await click(button('Produce'));
  await push({ type: 'ready' }, { type: 'end', ok: true });
  expect(JSON.parse(sent.at(-1) ?? '').request.body).toBe('{"port":"dock"}');
  expect(output()).not.toContain('offshore');
  expect(JSON.stringify(library)).not.toMatch(/arrived|offshore|where\?|Buoy/);
});

test('protocol clients confirm the resolved origin before retry and cancel on hide', async () => {
  const client = { kind: 'GraphQL', schema: '', operationName: '', variables: '{}' } as const;
  const request: ApiRequest = {
    id: 'query',
    name: 'Ships',
    folder: 'Public/Ships',
    auth: 'inherit',
    method: 'POST',
    client,
    description: '',
    settings: initialSettings,
    body: '{ ships }',
    url: 'http://127.0.0.1:8081/graphql',
    headers: [{ key: 'X-Password', enabled: true, value: '{{pin}}', description: '' }],
  };
  const collection = {
    id: 'c',
    name: 'Fleet',
    description: '',
    requests: [request],
    authorization: { '': 'basic', Public: 'none' } as const,
    variables: [{ key: 'pin', value: 'fixture-only', enabled: true, description: '' }],
  };
  let show: (shown: boolean) => void;
  function Screen() {
    const [shown, setShown] = useState(true);
    const typedStore = useTypedStore();
    show = setShown;
    return (
      <KeptScreen shown={shown}>
        <ProtocolPanel
          request={request}
          client={client}
          collection={collection}
          variables={collection.variables}
          typedStore={typedStore}
          onChange={() => {}}
        />
      </KeptScreen>
    );
  }
  const { follows, sent, platform, push } = protocolHost();
  await renderWithMesa(<Screen />, fakeBridge().bridge, platform);
  await click(tab('Authorization'));
  expect(authType()?.value).toBe('inherit');
  expect(document.body.textContent).toContain('Using Public (No auth)');
  await click(button('Send'));
  await push({ type: 'ready' }, { type: 'end', ok: false, reason: 'confirm_origin' });
  expect(sent).toHaveLength(1);
  expect(JSON.parse(sent[0] ?? '').authorization.Public).toBe('none');
  expect(JSON.parse(sent[0] ?? '').connection).toBeUndefined();
  const dialog = document.querySelector('[role="dialog"]');
  expect(dialog?.textContent).toContain('http://127.0.0.1:8081');
  expect(dialog?.textContent).not.toContain('fixture-only');
  await click(button('Send request'));
  await push({ type: 'ready' });
  expect(JSON.parse(sent[1] ?? '').connection.origin).toBe('http://127.0.0.1:8081');
  expect(button('Cancel')).toBeDefined();
  await act(async () => show(false));
  await act(async () => show(true));
  await attached();
  expect(labelled('Protocol events')?.textContent).toContain('Cancelled');
  expect(follows.calls.filter(([key]) => key === 'close')).toEqual([
    ['close', 'f1'],
    ['close', 'f2'],
  ]);
  await click(button('Send'));
  await push({ type: 'ready' });
  expect(sent).toHaveLength(3);
  expect(JSON.parse(sent[2] ?? '').connection).toBeUndefined();
  await click(button('Cancel'));

  let opened!: (id: string) => void;
  platform.follow.api = () =>
    new Promise<string>((resolve) => {
      opened = resolve;
    });
  await click(button('Send'));
  await click(button('Cancel'));
  expect(button('Stopping...')?.disabled).toBe(true);
  await act(async () => show(false));
  await act(async () => show(true));
  expect(button('Stopping...')?.disabled).toBe(true);
  await act(async () => opened('late'));
  expect(labelled('Protocol events')?.textContent).toContain('Cancelled');
  expect(follows.calls.at(-1)).toEqual(['close', 'late']);
  expect(follows.calls).not.toContainEqual(['ready', 'late']);
  expect(sent).toHaveLength(3);

  platform.follow.close = async () => {
    throw new Error('close failed');
  };
  await click(button('Send'));
  await act(async () => show(false));
  await act(async () => show(true));
  expect(button('Stopping...')?.disabled).toBe(true);
  await act(async () => opened('hidden'));
  expect(labelled('Protocol events')?.textContent).toContain('Could not confirm disconnection.');
});

test('protocol clients connect from the keyboard with an edited timeout and sum up failed checks', async () => {
  let request: ApiRequest = {
    id: 'socket',
    name: 'Ships',
    folder: '',
    method: 'GET',
    client: { kind: 'WebSocket', expected: 'dock' },
    description: '',
    settings: initialSettings,
    body: '',
    url: 'ws://127.0.0.1:8081/ships',
    headers: [],
  };
  const collection = { id: 'c', name: 'Fleet', description: '', requests: [], variables: [] };
  function Screen() {
    const [draft, change] = useState(request);
    const typedStore = useTypedStore();
    request = draft;
    return (
      draft.client && (
        <ProtocolPanel
          request={draft}
          client={draft.client}
          collection={collection}
          variables={[]}
          typedStore={typedStore}
          onChange={change}
        />
      )
    );
  }
  const { follows, sent, platform, push } = protocolHost();
  await renderWithMesa(<Screen />, fakeBridge().bridge, platform);
  await click(tab('Docs'));
  await fill(document.querySelector<HTMLTextAreaElement>('textarea'), 'Harbor feed');
  await click(tab('Settings'));
  const timeout = document.querySelector<HTMLInputElement>('input[id$="timeout"]');
  await act(async () => timeout?.focus());
  await fill(timeout, '90000');
  await act(async () => timeout?.blur());
  expect(request.description).toBe('Harbor feed');
  expect(document.body.textContent).toContain('Timeout 90 s.');

  const submit = () =>
    act(async () => (labelled('Request URL') as HTMLInputElement).form?.requestSubmit());
  await submit();
  await push({ type: 'ready' }, { type: 'connected' });
  expect(JSON.parse(sent[0] ?? '').request.settings.timeoutMs).toBe(90000);
  await submit();
  expect(sent).toHaveLength(1);
  const message = (sequence: number, direction: string, data: string) => ({
    type: 'message',
    sequence,
    direction,
    data,
    matches: direction === 'Sent' || data === 'dock',
  });
  await push(message(1, 'Sent', 'where?'), message(2, 'Received', 'dock'));
  await push(message(3, 'Received', 'away'));
  await click(button('Disconnect'));
  expect(labelled('Protocol events')?.textContent).toContain('1 of 2 replies did not match');
  expect(follows.calls.filter(([key]) => key === 'close')).toHaveLength(1);

  await fill(labelled('Request URL') as HTMLInputElement, ' ');
  await submit();
  expect(sent).toHaveLength(1);
});
