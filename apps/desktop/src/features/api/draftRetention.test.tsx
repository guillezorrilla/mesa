// @vitest-environment happy-dom
import type { ApiDraft, ApiLibrary, ApiRequest } from '@mesa/core/browser';
import { act } from 'react';
import { expect, test } from 'vitest';
import { attached, button, click, envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { initialSettings } from './editor/settings';
import { SessionDraftPanel } from './SessionDraftPanel';
import { OpenSessionDraft, type SessionDraft } from './sessionDraft';
import { type Studio, useStudio } from './useStudio';

function route(id: string): ApiRequest {
  return {
    id,
    name: id,
    method: 'GET',
    url: `https://example.invalid/${id}`,
    folder: '',
    headers: [],
    body: '',
    description: '',
    settings: initialSettings,
  };
}

const kept = route('ships');
const removed = route('boats');
const collection = {
  id: 'api',
  name: 'Harbor',
  description: '',
  variables: [],
  requests: [kept, removed],
};

test('undoing an unrelated import saves only tabs and selections that survived retirement', async () => {
  const workspace = {
    id: 'w',
    name: 'Local',
    collections: [collection],
    environments: [{ id: 'e', name: 'Local', variables: [] }],
    view: { current: removed.id, tabs: [kept.id, removed.id], activeEnv: 'e' },
  };
  const writes: ApiLibrary[] = [];
  const { bridge } = fakeBridge({
    'api save': (_, input) => {
      const data = JSON.parse(input ?? '{}');
      writes.push(data);
      return envelope({ ...data, revision: 2 });
    },
  });
  let studio: Studio;
  function Screen() {
    studio = useStudio({ revision: 1, workspaces: [workspace] });
    return null;
  }
  await renderWithMesa(<Screen />, bridge);
  await act(async () =>
    studio.migrate({
      workspace,
      draft: {
        collections: [{ ...collection, id: 'imported', requests: [] }],
        environments: [],
        warnings: [],
      },
      report: { counts: '', details: [], entries: [] },
    }),
  );
  await act(async () => studio.edit({ ...collection, requests: [kept] }));
  await act(async () => studio.undoImport());
  await act(async () => studio.save());
  const saved = writes[0]?.workspaces[0];
  expect(saved?.view).toEqual({ current: kept.id, tabs: [kept.id], activeEnv: 'e' });
  expect(saved?.collections).toEqual([{ ...collection, requests: [kept] }]);
});

test('a partial scan retains owners until the retirement review replaces them', async () => {
  const all = { ships: 'ships.ts', boats: 'boats.ts' };
  const remaining = { ships: 'ships.ts' };
  const draftOwners = { current: new Map<string, ApiDraft['owners']>() };
  const seen: ApiDraft['owners'][] = [];
  const opened: SessionDraft[] = [];
  let retiring = false;
  const { bridge } = fakeBridge({
    'api draft': (_, input) => {
      seen.push(JSON.parse(input ?? '{}').owners ?? {});
      return envelope({
        collection: retiring ? { ...collection, requests: [kept] } : collection,
        owners: retiring ? remaining : all,
        sources: [{ path: 'ships.ts', deleted: false }],
        retired: retiring ? [removed.id] : [],
        revision: String(seen.length),
        versions: {},
        compared: ['ships.ts'],
        head: null,
        created: 0,
        changed: 0,
        warnings: [],
      });
    },
  });
  await renderWithMesa(
    <OpenSessionDraft value={(draft) => opened.push(draft)}>
      <SessionDraftPanel draftOwners={draftOwners} project="harbor" session="a1" changes={[]} />
    </OpenSessionDraft>,
    bridge,
  );
  async function refresh() {
    await click(button('Pause refresh'));
    await click(button('Resume refresh'));
    await attached();
  }
  await attached();
  await click(button('Open in API Studio'));
  retiring = true;
  await refresh();
  await click(button('Open in API Studio'));
  await refresh();
  expect(seen.at(-1)).toEqual(all);
  const review = opened.at(-1);
  review?.rememberOwners?.(remaining);
  await refresh();
  expect(seen.at(-1)).toEqual(remaining);
  review?.rememberOwners?.(all);
  await refresh();
  expect(seen.at(-1)).toEqual(all);
});
