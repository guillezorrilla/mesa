// @vitest-environment happy-dom
import type { ApiDraft, ApiLibrary, ApiRequest } from '@mesa/core/browser';
import { act, useState } from 'react';
import { expect, test, vi } from 'vitest';
import { envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { initialSettings } from './editor/settings';
import type { SessionDraft } from './sessionDraft';
import { useBackendDraft } from './useBackendDraft';
import { type Studio, useStudio } from './useStudio';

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
