import type {
  ApiCollection,
  ApiImport,
  ApiLibrary,
  ApiPair,
  ApiRequest,
  ApiResponse,
  ApiWorkspace,
} from '@mesa/core/browser';
import { useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { SessionDraft } from './sessionDraft';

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

export function useStudio(initial: ApiLibrary) {
  const call = useCall();
  const [saved, setSaved] = useState(initial);
  const [library, setLibrary] = useState(initial);
  const [workspaceId, setWorkspace] = useState('');
  const [current, select] = useState('');
  const [activeEnv, activate] = useState('');
  const [tabs, setTabs] = useState<string[]>([]);
  const [error, setError] = useState('');
  const [pending, start] = useTransition();
  const [sending, setSending] = useState('');
  const [sources, setSources] = useState<Record<string, Omit<SessionDraft, 'data'>>>({});
  const [history, setHistory] = useState<
    Record<string, { response?: ApiResponse; error?: string }>
  >({});
  const workspaces = library.workspaces.length ? library.workspaces : [first];
  const workspace = workspaces.find((w) => w.id === workspaceId) ?? workspaces[0] ?? first;
  const { collections, environments } = workspace;
  const environment = environments.find((e) => e.id === current);
  const active = environments.find((e) => e.id === activeEnv);
  const requests = collections.flatMap((c) => c.requests);
  const request = requests.find((r) => r.id === current);
  const collection = environment
    ? undefined
    : (collections.find((c) => c.id === current || c.requests.some((r) => r.id === current)) ??
      collections[0]);
  const variables = [...(collection?.variables ?? []), ...(active?.variables ?? [])];
  const key = (id: string) => JSON.stringify([id, activeEnv]);
  const last = request ? history[key(request.id)] : undefined;
  const results: Record<string, ApiResponse> = {};
  for (const row of collection?.requests ?? []) {
    const response = history[key(row.id)]?.response;
    if (response) results[row.id] = response;
  }
  function switchWorkspace(id: string) {
    setWorkspace(id);
    select('');
    activate('');
    setTabs([]);
  }
  function update(patch: Partial<ApiWorkspace>) {
    setLibrary({ ...library, workspaces: replace(workspaces, { ...workspace, ...patch }) });
  }
  function edit(item: ApiCollection) {
    update({ collections: replace(collections, item) });
  }
  function open(row: ApiRequest) {
    select(row.id);
    setTabs((old) => (old.includes(row.id) ? old : [...old, row.id]));
  }
  function close(id: string) {
    const next = tabs.filter((t) => t !== id);
    setTabs(next);
    if (current === id) select(next.at(-1) ?? collection?.id ?? '');
  }
  function add(items: Pick<ApiImport, 'collections' | 'environments'>, source?: SessionDraft) {
    if (source) {
      const { project, checkout, file, session } = source;
      setSources((old) => ({
        ...old,
        ...Object.fromEntries(
          items.collections.map((c) => [c.id, { project, checkout, file, session }]),
        ),
      }));
    }
    update({
      collections: [...collections, ...items.collections],
      environments: [...environments, ...items.environments],
    });
    select(items.collections[0]?.id ?? items.environments[0]?.id ?? '');
  }
  function create(kind: NewKind, name: string, folder = '', copy: ApiPair[] = []) {
    const id = crypto.randomUUID();
    if (kind === 'workspace') {
      setLibrary({ ...library, workspaces: [...workspaces, { ...first, id, name }] });
      switchWorkspace(id);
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
        method: 'GET',
        description: '',
        headers: [],
        body: '',
        settings: {
          timeoutMs: 30000,
          verifyTls: true,
          followRedirects: false,
          maxRedirects: 10,
          httpVersion: 'Auto',
        },
      };
      edit({ ...collection, requests: [...collection.requests, row] });
      open(row);
    }
  }
  const dirty = saved !== library;
  const newer = initial.revision > saved.revision;
  if (newer && !dirty && !pending && !sending) adopt(initial);

  function adopt(data: ApiLibrary) {
    setSaved(data);
    setLibrary(data);
    setHistory({});
    setSources({});
    switchWorkspace('');
    setError('');
  }
  function save() {
    start(async () => {
      const result = await call('api.save', library);
      if (!result.ok) {
        setError(result.error.message);
        return;
      }
      setSaved(result.data);
      setLibrary(result.data);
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
  async function send(extra: ApiPair[] = []) {
    if (!request || sending) return;
    const id = key(request.id);
    setSending(id);
    const result = await call('api.send', { request, variables: [...variables, ...extra] });
    setHistory((old) => ({
      ...old,
      [id]: result.ok ? { response: result.data } : { error: result.error.message },
    }));
    setSending('');
  }
  return {
    workspaces,
    workspace,
    collection,
    source: collection ? sources[collection.id] : undefined,
    environment,
    activeEnv,
    activate,
    switchWorkspace,
    request,
    select,
    open,
    close,
    add,
    create,
    edit,
    save,
    reload,
    send,
    results,
    last,
    variables,
    error:
      newer && dirty
        ? 'The API library changed elsewhere. Your edits are still here. Reload to discard them.'
        : error,
    pending,
    busy: !!sending,
    dirty,
    tabs: tabs.map((id) => requests.find((r) => r.id === id)).filter((r): r is ApiRequest => !!r),
    change: (row: ApiRequest) =>
      collection && edit({ ...collection, requests: replace(collection.requests, row) }),
    changeEnv: (variables: ApiPair[]) =>
      environment && update({ environments: replace(environments, { ...environment, variables }) }),
  };
}
