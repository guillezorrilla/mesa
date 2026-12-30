// @vitest-environment happy-dom
import type { ApiDraft, ApiLibrary, ApiRequest } from '@mesa/core/browser';
import { act, useState } from 'react';
import { expect, test, vi } from 'vitest';
import { envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { initialSettings } from '../editor/settings';
import type { SessionDraft } from '../sessionDraft';
import { type Studio, useStudio } from '../useStudio';
import { type Linked, originOf, refresh } from './reconcile';
import { useBackendDraft } from './useBackendDraft';

test('backend sync persists the accepted baseline, discards reviews on reload and restores owners on undo', async () => {
  const request: ApiRequest = {
    id: 'r',
    name: 'Ships',
    method: 'GET',
    url: 'https://example.invalid/ships',
    body: 'example',
    folder: '',
    description: '',
    headers: [],
    settings: initialSettings,
  };
  const owners = { r: 'openapi.json' };
  const rememberOwners = vi.fn();
  function source(version: string): SessionDraft {
    const collection = {
      id: 'c',
      name: 'Harbor',
      description: '',
      variables: [],
      requests: version ? [{ ...request, body: version }] : [],
    };
    const baseline = {
      name: 'n',
      folder: 'f',
      description: 'd',
      method: 'm',
      body: version,
      checks: 'c',
      headers: 'h',
      query: 'q',
      base: 'b',
      keys: [],
    };
    const backend: ApiDraft = {
      collection,
      head: null,
      revision: version,
      created: 0,
      changed: 0,
      sources: [],
      compared: ['openapi.json'],
      warnings: [],
      retired: version ? [] : ['r'],
      owners: version ? owners : {},
      versions: version ? { r: version } : {},
      baselines: version ? { r: baseline } : {},
    };
    return {
      project: 'harbor',
      session: 'reef',
      file: 'openapi.json',
      backend,
      rememberOwners,
      data: { collections: [collection], environments: [], warnings: [] },
    };
  }
  let saved: ApiLibrary = { revision: 0, workspaces: [] };
  const { bridge } = fakeBridge({
    'api save': (_, input) => {
      saved = { ...JSON.parse(input ?? ''), revision: 1 };
      return envelope(saved);
    },
    'api list': () => envelope(saved),
    'api draft': (_, input) => {
      const { resolve } = JSON.parse(input ?? '');
      expect(resolve.baseline.body).toBe('first');
      expect(resolve.accepted).toBe('first');
      return envelope(resolve.incoming);
    },
  });
  let studio!: Studio;
  let review: ReturnType<typeof useBackendDraft>;
  let receive: (draft: SessionDraft) => void;
  function Screen() {
    const [draft, setDraft] = useState<SessionDraft>();
    receive = setDraft;
    studio = useStudio(saved);
    review = useBackendDraft(studio, draft, () => setDraft(undefined));
    return null;
  }
  await renderWithMesa(<Screen />, bridge);
  await act(async () => receive(source('first')));
  await act(async () => studio.save());
  expect(saved.workspaces[0]?.collections[0]?.origin?.baselines?.r?.body).toBe('first');

  // Reopen the saved library with no in-memory checkout history.
  await renderWithMesa(<Screen />, bridge);
  await act(async () => receive(source('second')));
  const decide = async () => {
    const item = review?.review[0];
    if (!item || !review) throw Error('Missing backend review');
    await act(async () => {
      await review?.resolve(item, true);
    });
  };
  await decide();
  expect(studio.collection?.requests[0]?.body).toBe('second');
  await act(async () => receive(source('')));
  await decide();
  expect(rememberOwners).toHaveBeenLastCalledWith({});
  await act(async () => review?.undo?.());
  expect(rememberOwners).toHaveBeenLastCalledWith(owners);
  expect(review?.review).toHaveLength(1);
  await act(async () => studio.reload());
  expect(review?.review).toHaveLength(0);
  expect(review?.undo).toBeUndefined();
  expect(studio.collection?.requests[0]?.body).toBe('first');
});

test('backend sync moves an edited route with its example, follows a new port and undoes both choices', async () => {
  const route = (id: string, path: string): ApiRequest => ({
    id,
    name: `POST ${path}`,
    method: 'POST',
    url: `{{baseUrl}}${path}`,
    body: '{}',
    folder: '',
    description: '',
    headers: [],
    settings: initialSettings,
  });
  const old = route('old', '/ships');
  const renamed = route('new', '/vessels');
  function source(row: ApiRequest, port: number): Linked {
    const collection = {
      id: 'c',
      name: 'Harbor',
      description: '',
      variables: [
        { key: 'baseUrl', value: `http://localhost:${port}`, enabled: true, description: '' },
      ],
      requests: [row],
    };
    return {
      project: 'harbor',
      session: 'reef',
      file: 'ships.ts',
      data: { collections: [collection], environments: [], warnings: [] },
      backend: {
        collection,
        head: null,
        revision: row.id,
        created: 1,
        changed: 0,
        sources: [],
        compared: ['ships.ts'],
        warnings: [],
        retired: [],
        moves: row === old ? {} : { [old.id]: row.id },
        owners: { [row.id]: 'ships.ts' },
        versions: { [row.id]: row.id },
        baselines: {},
      },
    };
  }
  const firstServer = source(old, 4242);
  const current = { ...firstServer.backend.collection, origin: originOf(firstServer) };
  const stopped = source(old, 4242);
  stopped.backend.collection.variables = [];
  const cleared = refresh(current, stopped).collection;
  expect(cleared.variables).toEqual([]);
  expect(cleared.origin?.baseUrl).toBeUndefined();
  const override = current.variables.map((row) => ({ ...row, value: 'https://example.invalid' }));
  expect(refresh({ ...current, variables: override }, stopped).collection.variables).toEqual(
    override,
  );
  const { bridge, calls } = fakeBridge({
    'api send': () => envelope({ status: 422 }),
    'api draft': (_, input) => {
      const { mine, incoming } = JSON.parse(input ?? '').resolve;
      return envelope({ ...incoming, body: mine.body });
    },
  });
  let studio!: Studio;
  let review: ReturnType<typeof useBackendDraft>;
  let receive: (draft: SessionDraft) => void;
  function Screen() {
    const [draft, setDraft] = useState<SessionDraft>();
    receive = setDraft;
    studio = useStudio({ revision: 0, workspaces: [] });
    review = useBackendDraft(studio, draft, () => setDraft(undefined));
    return null;
  }
  await renderWithMesa(<Screen />, bridge);
  await act(async () => receive(source(old, 4242)));
  await act(async () => studio.open(old));
  await act(async () => studio.change({ ...old, body: '{"size":42}' }));
  await act(async () => studio.send());
  await act(async () => {
    if (studio.last) studio.exchanges.pin(studio.last);
  });
  await act(async () => receive(source(renamed, 4343)));
  const ids = () => studio.collection?.requests.map((row) => row.id);
  const decide = async (accept: boolean) => {
    const item = review?.review[0];
    if (!item) throw Error('Missing backend review');
    await act(async () => {
      await review?.resolve(item, accept);
    });
  };
  expect(ids()).toEqual(['old']);
  expect(review?.review).toHaveLength(1);
  expect(studio.collection?.variables[0]?.value).toBe('http://localhost:4343');

  await act(async () => studio.open(old));
  await decide(true);
  expect(studio.request).toMatchObject({ id: 'new', body: '{"size":42}', url: renamed.url });
  expect(studio.last?.pinned).toBe(true);
  await act(async () => review?.undo?.());
  expect(studio.request).toMatchObject({ id: 'old', body: '{"size":42}' });
  expect(studio.last?.pinned).toBe(true);

  await decide(false);
  expect(ids()).toEqual(['old', 'new']);
  await act(async () => receive(source(renamed, 4343)));
  expect(ids()).toEqual(['old', 'new']);
  expect(review?.review).toHaveLength(0);
  expect(calls.filter((args) => args.includes('send'))).toHaveLength(1);
});
