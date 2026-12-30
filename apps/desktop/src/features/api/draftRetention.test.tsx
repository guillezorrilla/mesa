// @vitest-environment happy-dom
import type { ApiDraft, ApiLibrary, ApiRequest, ApiWorkspace } from '@mesa/core/browser';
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

test('a migration batch undoes from either workspace only after newer imports and edits are resolved', async () => {
  const west: ApiWorkspace = {
    id: 'west',
    name: 'West',
    collections: [collection],
    environments: [],
    view: { current: kept.id, tabs: [kept.id] },
  };
  const original = { id: 'e', name: 'Original', variables: [] };
  const east: ApiWorkspace = {
    id: 'east',
    name: 'East',
    collections: [],
    environments: [original],
  };
  const incoming = { ...original, name: 'Incoming' };
  const added = { ...collection, id: 'new', requests: [route('tide')] };
  const first = {
    workspace: west,
    draft: { collections: [added], environments: [], warnings: [] },
    report: { counts: 'West report', details: [], entries: [] },
  };
  const second = {
    workspace: east,
    draft: { collections: [], environments: [incoming], warnings: [] },
    report: { counts: 'East report', details: [], entries: [] },
  };
  let studio!: Studio;
  function Screen() {
    studio = useStudio({ revision: 1, workspaces: [west, east] });
    return null;
  }
  await renderWithMesa(<Screen />, fakeBridge({}).bridge);
  await act(async () => studio.migrate([first, first]));
  expect(studio.dirty).toBe(false);
  await act(async () => studio.migrate([first, second]));
  expect(studio.importReport).toBe(first.report);
  expect(studio.importWorkspaceCount).toBe(2);
  await act(async () => studio.open(removed));
  await act(async () => studio.edit({ ...collection, description: 'Keep this edit' }));
  await act(async () => studio.switchWorkspace(east.id));
  expect(studio.importReport).toBe(second.report);
  expect(studio.environment).toEqual(incoming);

  await act(async () =>
    studio.migrate({
      ...second,
      workspace: studio.workspace,
      draft: { ...second.draft, environments: [{ ...incoming, id: 'extra' }] },
    }),
  );
  await act(async () => studio.switchWorkspace(west.id));
  await act(async () => studio.undoImport());
  expect(studio.error).toContain('newer import in East');
  expect(studio.workspace.collections).toContain(added);
  await act(async () => studio.switchWorkspace(east.id));
  await act(async () => studio.undoImport());
  expect(studio.importWorkspaceCount).toBe(2);
  await act(async () => studio.editEnvironment({ ...incoming, name: 'Edited' }));
  await act(async () => studio.switchWorkspace(west.id));
  await act(async () => studio.undoImport());
  expect(studio.error).toContain('Undo would discard your edits');
  expect(studio.workspace.collections).toContain(added);

  await act(async () => studio.switchWorkspace(east.id));
  expect(studio.environment?.name).toBe('Edited');
  await act(async () => studio.editEnvironment(incoming));
  await act(async () => studio.undoImport());
  expect(studio.workspace.environments).toEqual([original]);
  expect(studio.importReport).toBeUndefined();
  await act(async () => studio.switchWorkspace(west.id));
  expect(studio.importReport).toBeUndefined();
  expect(studio.workspace.collections).toEqual([{ ...collection, description: 'Keep this edit' }]);
  expect(studio.request?.id).toBe(removed.id);
  expect(studio.tabs).toEqual([kept, removed]);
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
