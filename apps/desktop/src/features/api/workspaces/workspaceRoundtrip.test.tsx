// @vitest-environment happy-dom
import type { ApiLibrary } from '@mesa/core/browser';
import { act } from 'react';
import { assert, expect, test } from 'vitest';
import { envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { type Studio, useStudio } from '../useStudio';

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
