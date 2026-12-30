import type {
  ApiCollection,
  ApiEnvironment,
  ApiImport,
  ApiLibrary,
  ApiPair,
  ApiPreset,
  ApiProtocol,
  ApiRequest,
  ApiSettings,
  ApiWorkspace,
} from '@mesa/core/browser';
import { useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { useExchanges } from './editor/response/useExchanges';
import { applyDefaults, initialSettings } from './editor/settings';
import { applyImport, restoreImport } from './import/migration';
import type { Migration } from './import/review';
import type { SessionDraft } from './sessionDraft';
import { duplicateWorkspace } from './workspaces/duplicateWorkspace';

const first: ApiWorkspace = {
  id: 'local',
  name: 'My workspace',
  collections: [],
  environments: [],
};
const replace = <T extends { id: string }>(list: T[], item: T) =>
  list.map((old) => (old.id === item.id ? item : old));
export type NewKind = 'workspace' | 'collection' | 'environment' | 'request';
export type Studio = ReturnType<typeof useStudio>;

// A partial undo can keep other edits, including a route removed since the import.
function validView(
  { collections, environments }: ApiWorkspace,
  view: ApiWorkspace['view'],
  fallback?: string,
) {
  if (!view) return;
  const ids = new Set(collections.flatMap((c) => c.requests.map((r) => r.id)));
  const tabs = view.tabs?.filter((id) => ids.has(id));
  const { current, activeEnv } = view;
  const available =
    !current ||
    ids.has(current) ||
    collections.some((c) => c.id === current) ||
    environments.some((e) => e.id === current);
  return {
    ...view,
    tabs,
    current: available ? current : (fallback ?? tabs?.at(-1) ?? ''),
    activeEnv: activeEnv && !environments.some((e) => e.id === activeEnv) ? '' : activeEnv,
  };
}

export function useStudio(initial: ApiLibrary, reviewing = false) {
  const call = useCall();
  const [collectionView, setCollectionView] = useState<{ id: string; tab: string }>();
  const [saved, setSaved] = useState(initial);
  const [library, setLibrary] = useState(initial);
  const [adoption, setAdoption] = useState(0);
  const [error, setError] = useState('');
  const [pending, start] = useTransition();
  const [imports, setImports] = useState<Migration[]>([]);
  const workspaces = library.workspaces.length ? library.workspaces : [first];
  const workspace =
    workspaces.find((w) => !w.archived && w.id === library.activeWorkspace) ??
    workspaces.find((w) => !w.archived) ??
    first;
  const { collections, environments, view } = workspace;
  const { current = '', activeEnv = '', tabs = [] } = view ?? {};
  // Navigation is saved on demand, but only definition edits warrant a discard prompt.
  const baseline = saved.workspaces.length ? saved.workspaces : [first];
  const byId = new Map(baseline.map((w) => [w.id, w]));
  function changed(w: ApiWorkspace) {
    const old = byId.get(w.id);
    return (
      !old ||
      old.name !== w.name ||
      !!old.archived !== !!w.archived ||
      old.presets !== w.presets ||
      old.defaults !== w.defaults ||
      old.collections !== w.collections ||
      old.environments !== w.environments
    );
  }
  const environment = environments.find((e) => e.id === current);
  const active = environments.find((e) => e.id === activeEnv);
  const requests = collections.flatMap((c) => c.requests);
  const request = requests.find((r) => r.id === current);
  const collection = environment
    ? undefined
    : (collections.find((c) => c.id === current || c.requests.some((r) => r.id === current)) ??
      collections[0]);
  const variables = [...(collection?.variables ?? []), ...(active?.variables ?? [])];
  const exchanges = useExchanges(workspace.id, collection, request, active);
  function switchWorkspace(id: string) {
    const target = workspaces.find((w) => w.id === id);
    if (target?.archived) return setError(`Restore ${target.name} before opening its draft.`);
    if (target) setLibrary({ ...library, activeWorkspace: id });
  }
  function append(item: ApiWorkspace) {
    setLibrary({ ...library, activeWorkspace: item.id, workspaces: [...workspaces, item] });
  }
  function update(patch: Partial<ApiWorkspace>, activeWorkspace = workspace.id) {
    setLibrary({
      ...library,
      activeWorkspace,
      workspaces: replace(workspaces, { ...workspace, ...patch }),
    });
  }
  function archive() {
    const next = workspaces.find((w) => w.id !== workspace.id && !w.archived);
    if (next) update({ archived: true }, next.id);
  }
  function restore(id: string) {
    const item = workspaces.find((w) => w.id === id && w.archived);
    if (item)
      setLibrary({
        ...library,
        activeWorkspace: id,
        workspaces: replace(workspaces, { ...item, archived: false }),
      });
  }
  function setDefaults(defaults: ApiSettings) {
    update({
      defaults,
      collections: collections.map((c) => ({
        ...c,
        requests: c.requests.map((row) => {
          const settings = applyDefaults(
            row.settings,
            workspace.defaults ?? initialSettings,
            defaults,
          );
          return settings === row.settings ? row : { ...row, settings };
        }),
      })),
    });
  }
  function edit(item: ApiCollection) {
    const next = replace(collections, item);
    const previous = collections.find((c) => c.id === item.id);
    if (previous && item.requests.length < previous.requests.length) {
      update({
        collections: next,
        view: validView({ ...workspace, collections: next }, view, item.id),
      });
    } else update({ collections: next });
  }
  function receive(item: ApiCollection) {
    const existing = collections.find((c) => c.id === item.id);
    const next =
      existing === item
        ? collections
        : existing
          ? replace(collections, item)
          : [...collections, item];
    update({
      collections: next,
      view: validView(
        { ...workspace, collections: next },
        { ...view, current: item.id, activeEnv: '' },
      ),
    });
    setCollectionView(undefined);
    setError('');
  }
  function editEnvironment(item: ApiEnvironment) {
    update({ environments: replace(environments, item) });
  }
  function openView(id: string) {
    return { ...view, current: id, tabs: tabs.includes(id) ? tabs : [...tabs, id] };
  }
  function close(id: string) {
    const next = tabs.filter((t) => t !== id);
    update({
      view: {
        ...view,
        tabs: next,
        current: current === id ? (next.at(-1) ?? collection?.id ?? '') : current,
      },
    });
  }
  function add(items: Pick<ApiImport, 'collections' | 'environments'>) {
    update({
      collections: [...collections, ...items.collections],
      environments: [...environments, ...items.environments],
      view: { ...view, current: items.collections[0]?.id ?? items.environments[0]?.id ?? '' },
    });
  }
  const lastImport = imports.find((entry) => entry.workspace.id === workspace.id);
  function migrate(
    { workspace: destination, draft, report }: Migration,
    sessionDraft?: SessionDraft,
  ) {
    if (sessionDraft) {
      const { project, checkout, file, session } = sessionDraft;
      const source = { project, checkout, file, session };
      draft = { ...draft, collections: draft.collections.map((c) => ({ ...c, source })) };
    }
    const next = applyImport(destination, draft);
    next.view = validView(next, {
      ...destination.view,
      current: draft.collections[0]?.id ?? draft.environments[0]?.id ?? '',
    });
    setImports([{ draft, report, workspace: destination }, ...imports]);
    setLibrary({
      ...library,
      activeWorkspace: destination.id,
      workspaces: replace(workspaces, next),
    });
    setCollectionView(undefined);
    setError('');
  }
  function undoImport() {
    if (!lastImport) return;
    const restored = restoreImport(lastImport.workspace, workspace, lastImport.draft);
    if (!restored) return setError('An imported item changed. Undo would discard your edits.');
    update({ ...restored, view: validView(restored, lastImport.workspace.view) });
    setImports(imports.filter((entry) => entry !== lastImport));
    setError('');
  }
  function create(
    kind: NewKind,
    name: string,
    folder = '',
    copy: ApiPair[] = [],
    client?: ApiProtocol,
  ) {
    const id = crypto.randomUUID();
    if (kind === 'workspace') {
      append({ ...first, id, name });
    } else if (kind === 'environment') {
      add({ collections: [], environments: [{ id, name, variables: copy }] });
    } else if (kind === 'collection') {
      add({
        collections: [{ id, name, description: '', requests: [], variables: [] }],
        environments: [],
      });
    } else if (collection) {
      const row: ApiRequest = {
        id,
        name,
        folder,
        url: '',
        ...(client && { client }),
        method: client && ['GraphQL', 'SOAP', 'gRPC'].includes(client.kind) ? 'POST' : 'GET',
        description: '',
        headers: [],
        body: '',
        settings: workspace.defaults ?? initialSettings,
      };
      update({
        collections: replace(collections, {
          ...collection,
          requests: [...collection.requests, row],
        }),
        view: openView(id),
      });
    }
  }
  const dirty = workspaces.some(changed);
  const newer = initial.revision > saved.revision;
  // Keep a review tied to the workspace it opened against until the dialog closes.
  if (newer && !reviewing && !dirty && !pending && !exchanges.busy) adopt(initial);

  function adopt(data: ApiLibrary) {
    setAdoption((previous) => previous + 1);
    setSaved(data);
    setLibrary(data);
    exchanges.clear();
    setCollectionView(undefined);
    setImports([]);
    setError('');
  }
  function save() {
    start(async () => {
      const result = await call('api.save', library);
      if (!result.ok) {
        setError(result.error.message);
        return;
      }
      // Saving changes only the revision. Preserve draft identities used for exchange comparisons.
      const saved = { ...library, revision: result.data.revision };
      setSaved(saved);
      setLibrary(saved);
      setError('');
    });
  }
  function reload() {
    start(async () => {
      const result = await call('api.list');
      if (!result.ok) {
        setError(result.error.message);
        return;
      }
      adopt(result.data);
    });
  }
  return {
    adoption,
    workspaces,
    workspace,
    removePreset: (preset: ApiPreset) =>
      update({ presets: workspace.presets?.filter((p) => p !== preset) }),
    savePreset: (preset: ApiPreset) => update({ presets: [...(workspace.presets ?? []), preset] }),
    collection,
    source: collection?.origin ?? collection?.source,
    environment,
    activeEnv,
    active,
    activate: (activeEnv: string) => update({ view: { ...view, activeEnv } }),
    switchWorkspace,
    rename: (name: string) => update({ name }),
    duplicate: (name: string) => append(duplicateWorkspace(workspace, name)),
    archive,
    restore,
    request,
    collectionTab: collectionView?.id === current ? collectionView.tab : 'overview',
    select: (id: string, tab = 'overview') => {
      setCollectionView({ id, tab });
      if (id !== current) update({ view: { ...view, current: id } });
    },
    open: (row: ApiRequest) => update({ view: openView(row.id) }),
    close,
    receive,
    add,
    migrate,
    importReport: lastImport?.report,
    undoImport,
    create,
    edit,
    save,
    reload,
    exchanges,
    setDefaults,
    send: exchanges.send,
    results: exchanges.results,
    last: exchanges.last,
    variables,
    error:
      newer && dirty
        ? 'The API library changed elsewhere. Your edits are still here. Reload to discard them.'
        : error,
    pending,
    busy: exchanges.busy,
    dirty,
    revision: saved.revision,
    workspaceDirty: changed(workspace),
    canSave: saved !== library,
    tabs: tabs.map((id) => requests.find((r) => r.id === id)).filter((r): r is ApiRequest => !!r),
    change: (row: ApiRequest) =>
      collection && edit({ ...collection, requests: replace(collection.requests, row) }),
    editEnvironment,
    changeEnv: (variables: ApiPair[]) =>
      environment && editEnvironment({ ...environment, variables }),
  };
}
