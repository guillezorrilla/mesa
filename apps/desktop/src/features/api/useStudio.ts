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
import { useEffect, useEffectEvent, useRef, useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { useExchanges } from './editor/response/useExchanges';
import { applyDefaults, initialSettings } from './editor/settings';
import { applyImport, type ImportBatch, restoreImport, validView } from './import/migration';
import { checkpoint, reopen } from './import/recovery';
import type { Migration } from './import/review';
import type { SessionDraft } from './sessionDraft';
import { duplicateWorkspace } from './workspaces/duplicateWorkspace';
import { type Navigation, navigationOf, resume } from './workspaces/navigation';
import { withItem } from './workspaces/withItem';

const first: ApiWorkspace = {
  id: 'local',
  name: 'My workspace',
  collections: [],
  environments: [],
};
const replace = <T extends { id: string }>(list: T[], item: T) =>
  list.map((old) => (old.id === item.id ? item : old));
function untitledName(requests: ApiRequest[]) {
  const names = new Set(requests.map((r) => r.name));
  const base = 'Untitled request';
  if (!names.has(base)) return base;
  let n = 2;
  while (names.has(`${base} ${n}`)) n++;
  return `${base} ${n}`;
}

export type NewKind = 'workspace' | 'collection' | 'environment' | 'request';
export type Studio = ReturnType<typeof useStudio>;

export function useStudio(
  initial: ApiLibrary,
  reviewing = false,
  navigation?: { kept: Navigation; keep: (next: Navigation) => void },
) {
  const call = useCall();
  const [collectionView, setCollectionView] = useState<{ id: string; tab: string }>();
  const [saved, setSaved] = useState(() => resume(initial, navigation?.kept ?? {}));
  const [library, setLibrary] = useState(saved);
  const previous = useRef<Navigation | undefined>(undefined);
  const keep = useEffectEvent((now: ApiLibrary) => {
    if (!navigation) return;
    const last = previous.current;
    const views = last?.views;
    if (
      views &&
      last.active === now.activeWorkspace &&
      Object.keys(views).length === now.workspaces.length &&
      now.workspaces.every(({ id, view }) => Object.hasOwn(views, id) && views[id] === view)
    )
      return;
    const next = navigationOf(now);
    previous.current = next;
    if (JSON.stringify(last) !== JSON.stringify(next)) navigation.keep(next);
  });
  useEffect(() => keep(library), [library]);
  const [adoption, setAdoption] = useState(0);
  const [error, setError] = useState<string | { undo: string }>('');
  const [pending, start] = useTransition();
  const [imports, setImports] = useState<ImportBatch[]>(() => reopen(initial));
  const workspaces = library.workspaces.length ? library.workspaces : [first];
  const workspace =
    workspaces.find((w) => !w.archived && w.id === library.activeWorkspace) ??
    workspaces.find((w) => !w.archived) ??
    first;
  const { collections, environments, view } = workspace;
  const { current = '', activeEnv = '', tabs = [] } = view ?? {};
  // Navigation is kept as it changes, so only definition edits warrant a discard prompt.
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
  const savedRequests = new Map(
    byId.get(workspace.id)?.collections.flatMap((c) => c.requests.map((r) => [r.id, r] as const)),
  );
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
  /** `moved` names a request whose ID changed, so its tab and responses follow it. */
  function edit(item: ApiCollection, moved?: { from: string; to: string }) {
    const next = replace(collections, item);
    if (moved) {
      const follow = (id: string) => (id === moved.from ? moved.to : id);
      exchanges.follow(moved.from, moved.to);
      update({
        collections: next,
        view: view && { ...view, current: follow(current), tabs: tabs.map(follow) },
      });
      return;
    }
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
  function close(ids: string[]) {
    const next = tabs.filter((t) => !ids.includes(t));
    update({
      view: {
        ...view,
        tabs: next,
        current: ids.includes(current) ? (next.at(-1) ?? collection?.id ?? '') : current,
      },
    });
  }
  function duplicateRequest(row: ApiRequest) {
    const target = collections.find((c) => c.requests.includes(row));
    if (!target) return;
    const copy = { ...structuredClone(row), id: crypto.randomUUID(), name: `${row.name} copy` };
    const at = target.requests.indexOf(row) + 1;
    update({
      collections: replace(collections, {
        ...target,
        requests: [...target.requests.slice(0, at), copy, ...target.requests.slice(at)],
      }),
      view: openView(copy.id),
    });
  }
  function add(items: Pick<ApiImport, 'collections' | 'environments'>) {
    update({
      collections: [...collections, ...items.collections],
      environments: [...environments, ...items.environments],
      view: { ...view, current: items.collections[0]?.id ?? items.environments[0]?.id ?? '' },
    });
  }
  const lastImport = imports.find((batch) => batch.has(workspace.id));
  function migrate(input: Migration | Migration[], sessionDraft?: SessionDraft) {
    const entries = Array.isArray(input) ? input : [input];
    const destination = entries[0]?.workspace.id;
    if (!destination) return;
    const source = sessionDraft && {
      project: sessionDraft.project,
      checkout: sessionDraft.checkout,
      file: sessionDraft.file,
      session: sessionDraft.session,
    };
    const next = applyImport(workspaces, entries, source);
    if (!next) return setError('Import destinations changed. Review the workspaces again.');
    setImports([next.batch, ...imports]);
    setLibrary({ ...library, activeWorkspace: destination, workspaces: next.workspaces });
    setCollectionView(undefined);
    setError('');
  }
  function undoImport() {
    if (!lastImport || pending) return;
    if (newer) return setError('Reload the newer library before undoing this import.');
    for (const batch of imports) {
      if (batch === lastImport) break;
      for (const [id, entry] of batch) {
        if (lastImport.has(id))
          return setError(`Undo the newer import in ${entry.workspace.name} first.`);
      }
    }
    const restored = restoreImport(workspaces, lastImport);
    if (!restored) return setError('An imported item changed. Undo would discard your edits.');
    setLibrary({ ...library, workspaces: restored });
    setImports(imports.filter((batch) => batch !== lastImport));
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
    } else {
      const target = collection ?? collections[0];
      const row: ApiRequest = {
        id,
        name: name || untitledName(requests),
        folder,
        url: '',
        ...(client && { client }),
        method: client && ['GraphQL', 'SOAP', 'gRPC', 'MCP'].includes(client.kind) ? 'POST' : 'GET',
        description: '',
        headers: [],
        body: '',
        settings: workspace.defaults ?? initialSettings,
      };
      update({
        collections: target
          ? replace(collections, { ...target, requests: [...target.requests, row] })
          : [
              {
                id: crypto.randomUUID(),
                name: 'My collection',
                description: '',
                variables: [],
                requests: [row],
              },
            ],
        view: openView(id),
      });
    }
  }
  const dirty = workspaces.some(changed);
  const newer = initial.revision > saved.revision;
  // Keep a review tied to the workspace it opened against until the dialog closes.
  if (newer && !reviewing && !dirty && !pending && !exchanges.busy)
    adopt(resume(initial, navigationOf(library)));

  function adopt(data: ApiLibrary) {
    setAdoption((previous) => previous + 1);
    setSaved(data);
    setLibrary(data);
    exchanges.clear();
    setCollectionView(undefined);
    setImports(reopen(data));
    setError('');
  }
  function save(keepUndo: boolean, workspaces = library.workspaces) {
    start(async () => {
      const importUndo = keepUndo
        ? checkpoint(library.revision, imports[0], workspaces)
        : undefined;
      const result = await call('api.save', {
        ...library,
        workspaces,
        importUndo,
        undoUnavailable: undefined,
      });
      if (!result.ok) {
        const details = result.error.details as { reason?: string } | undefined;
        setError(
          importUndo && details?.reason === 'invalid_import_undo'
            ? { undo: result.error.message }
            : result.error.message,
        );
        return;
      }
      if (!keepUndo) setImports(imports.slice(1));
      // Preserve draft identities used for exchange comparisons.
      const next = {
        ...result.data,
        workspaces: library.workspaces,
        secretsUnavailable: library.secretsUnavailable,
      };
      setSaved(workspaces === library.workspaces ? next : { ...result.data, workspaces });
      setLibrary(next);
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
    duplicateRequest,
    receive,
    add,
    migrate,
    importReport: lastImport?.get(workspace.id)?.report,
    importWorkspaceCount: lastImport?.size ?? 0,
    undoImport,
    create,
    edit,
    save: () => save(true),
    /** Saves one request, environment or collection and leaves every other draft as it is. */
    saveOne: (id: string) => {
      const next = withItem(saved.workspaces, workspace, id);
      if (next !== saved.workspaces) save(true, next);
    },
    saveWithoutUndo: typeof error !== 'string' && !newer ? () => save(false) : undefined,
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
        : typeof error !== 'string'
          ? `Cannot keep undo for the latest import. ${error.undo}`
          : error ||
            (library.undoUnavailable
              ? 'Import undo could not be unlocked. Reload to retry. Saving will discard the checkpoint.'
              : library.secretsUnavailable
                ? 'Saved secret values could not be unlocked, so their variables are blank. Reload to retry.'
                : ''),
    pending,
    busy: exchanges.busy,
    dirty,
    revision: saved.revision,
    workspaceDirty: changed(workspace),
    canSave: saved !== library,
    savedRequests,
    tabs: tabs.map((id) => requests.find((r) => r.id === id)).filter((r): r is ApiRequest => !!r),
    change: (row: ApiRequest) =>
      collection && edit({ ...collection, requests: replace(collection.requests, row) }),
    editEnvironment,
    changeEnv: (variables: ApiPair[]) =>
      environment && editEnvironment({ ...environment, variables }),
  };
}
