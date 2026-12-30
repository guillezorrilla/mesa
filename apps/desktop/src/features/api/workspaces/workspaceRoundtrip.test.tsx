// @vitest-environment happy-dom
import type { ApiLibrary } from '@mesa/core/browser';
import { act, useState } from 'react';
import { assert, beforeEach, expect, test } from 'vitest';
import { PlaceContext, THIS_MAC } from '@/lib/place/usePlace';
import { attached, envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { initialSettings } from '../editor/settings';
import { type Studio, useStudio } from '../useStudio';
import { useKeptNavigation } from './useKeptNavigation';

beforeEach(() => localStorage.clear());

test('workspace roundtrip keeps drafts, open requests and environments isolated across copies', async () => {
  const initial: ApiLibrary = {
    revision: 1,
    activeWorkspace: 'main',
    workspaces: [
      {
        id: 'main',
        name: 'Harbor',
        collections: [{ id: 'c', name: 'Fleet', description: '', variables: [], requests: [] }],
        environments: [{ id: 'dev', name: 'Local', variables: [] }],
      },
    ],
  };
  let persisted = initial;
  const { bridge } = fakeBridge({
    'api save': (_, input) => {
      persisted = JSON.parse(input ?? '');
      return envelope(persisted);
    },
    'api list': () => envelope(persisted),
    'api send': () => envelope({ status: 200, elapsedMs: 20, bytes: 2, headers: [], body: '{}' }),
  });
  let s!: Studio;
  function Probe() {
    s = useStudio(initial);
    return null;
  }
  await renderWithMesa(<Probe />, bridge);
  await act(async () => s.activate('dev'));
  expect(s.workspaceDirty).toBe(false);
  await act(async () => s.create('request', 'List ships'));
  assert(s.request);
  const list = { ...s.request, url: 'https://example.invalid/ships' };
  await act(async () => s.change(list));
  await act(async () => s.create('request', 'Get ship', 'Ships'));
  const original = { ...s.request, url: `${list.url}/1` };
  await act(async () => s.change(original));
  await act(async () => s.send());
  expect(s.workspaceDirty).toBe(true);

  await act(async () => s.duplicate('Sandbox'));
  const copy = s.workspace.id;
  expect(copy).not.toBe('main');
  expect(s.collection?.id).not.toBe('c');
  expect(s.active?.name).toBe('Local');
  expect(s.active?.id).not.toBe('dev');
  expect(s.tabs.map((r) => r.name)).toEqual(['List ships', 'Get ship']);
  expect(s.request).toEqual(s.tabs[1]);
  expect(s.request.id).not.toBe(original.id);
  expect(s.request.url).toBe(original.url);
  expect(s.last).toBeUndefined();
  await act(async () => s.rename('Training'));
  const draft = { ...s.request, url: `${list.url}/2` };
  await act(async () => s.change(draft));
  await act(async () => s.switchWorkspace('main'));
  expect(s.request).toEqual(original);
  expect(s.last?.response?.status).toBe(200);
  await act(async () => s.switchWorkspace(copy));
  expect(s.request).toEqual(draft);

  await act(async () => s.archive());
  expect(s.workspace.id).toBe('main');
  expect(s.workspaces.find((w) => w.id === copy)?.archived).toBe(true);
  await act(async () => s.archive());
  expect(s.workspaces.filter((w) => !w.archived).map((w) => w.id)).toEqual(['main']);
  await act(async () => s.restore(copy));
  expect(s.workspace.id).toBe(copy);
  expect(s.canSave).toBe(true);
  await act(async () => s.save());
  expect(s.workspaceDirty).toBe(false);
  await act(async () => s.switchWorkspace('main'));
  await act(async () => s.reload());
  expect(s.workspace.name).toBe('Training');
  expect(s.request).toEqual(draft);
  expect(s.tabs.map((r) => r.name)).toEqual(['List ships', 'Get ship']);
  expect(s.active?.name).toBe('Local');
  await act(async () => s.switchWorkspace('main'));
  expect(s.request).toEqual(original);
  expect(s.active?.id).toBe('dev');
});

test('workspace roundtrip reopens unsaved tabs per machine and through a change made elsewhere', async () => {
  const row = (id: string) => ({
    id,
    name: `Route ${id}`,
    folder: 'Fleet/Ships',
    method: 'GET',
    url: 'https://private-host.invalid/ships',
    headers: [],
    body: '',
    description: '',
    settings: initialSettings,
  });
  const source = { project: 'harbor', session: 'reef', file: 'api/openapi.yaml' };
  const library = (revision: number, ids: string[]): ApiLibrary => ({
    revision,
    activeWorkspace: 'west',
    workspaces: ['west', 'east'].map((id) => ({
      id,
      name: `Workspace ${id}`,
      collections: [
        {
          id: `${id}-fleet`,
          name: 'Fleet',
          description: '',
          variables: [],
          source,
          requests: ids.map((name) => row(`${id}-${name}`)),
        },
      ],
      environments: [{ id: `${id}-env`, name: 'Staging', variables: [] }],
      view: { current: `${id}-list`, tabs: [`${id}-list`] },
    })),
  });
  let s!: Studio;
  function Library(props: { data: ApiLibrary; navigation: ReturnType<typeof useKeptNavigation> }) {
    s = useStudio(props.data, false, props.navigation);
    return null;
  }
  function Screen({ data }: { data: ApiLibrary }) {
    const navigation = useKeptNavigation();
    return navigation.ready && <Library data={data} navigation={navigation} />;
  }
  let refresh!: (data: ApiLibrary) => void;
  function Window({ machine }: { machine?: string }) {
    const [data, setData] = useState(library(1, ['list', 'get', 'drop']));
    refresh = setData;
    return (
      <PlaceContext value={{ ...THIS_MAC, machine }}>
        <Screen data={data} />
      </PlaceContext>
    );
  }
  const { bridge, calls } = fakeBridge();
  async function open(machine?: string) {
    await renderWithMesa(<Window machine={machine} />, bridge);
    await attached();
  }
  const place = () => [s.workspace.id, s.active?.id, s.request?.id, s.tabs.map((r) => r.id)];
  await open();
  await act(async () => s.switchWorkspace('east'));
  for (const name of ['drop', 'get']) await act(async () => s.open(row(`east-${name}`)));
  await act(async () => s.activate('east-env'));
  const left = ['east', 'east-env', 'east-get', ['east-list', 'east-drop', 'east-get']];
  expect(place()).toEqual(left);
  expect(s.dirty).toBe(false);

  await open('dock');
  expect(place()).toEqual(['west', undefined, 'west-list', ['west-list']]);
  await open();
  expect(place()).toEqual(left);
  expect(s.source).toEqual(source);
  expect(s.canSave).toBe(false);

  await act(async () => refresh(library(2, ['list', 'get'])));
  expect(s.revision).toBe(2);
  expect(place()).toEqual(['east', 'east-env', 'east-get', ['east-list', 'east-get']]);
  await act(async () => refresh(library(3, ['list'])));
  expect(place()).toEqual(['east', undefined, 'east-list', ['east-list']]);
  expect(JSON.stringify({ ...localStorage })).not.toMatch(/private-host|Route|Workspace|harbor/);
  expect(calls.some((args) => args.includes('save'))).toBe(false);
});
