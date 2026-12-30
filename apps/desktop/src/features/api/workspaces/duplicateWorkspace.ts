import type { ApiWorkspace } from '@mesa/core/browser';

// A session draft and a duplicated workspace both need independent request identities.
export function copyDefinitions<T extends Pick<ApiWorkspace, 'collections' | 'environments'>>(
  original: T,
  ids = new Map<string, string>(),
): T {
  const copy = structuredClone(original);
  function rekey(item: { id: string }) {
    const id = crypto.randomUUID();
    ids.set(item.id, id);
    item.id = id;
  }
  for (const collection of copy.collections) {
    // A copy keeps its source link, but only the original IDs can receive backend updates.
    if (collection.origin) {
      const { project, checkout, session, file } = collection.origin;
      collection.source = { project, checkout, session, file };
      delete collection.origin;
    }
    rekey(collection);
    for (const request of collection.requests) rekey(request);
  }
  for (const environment of copy.environments) rekey(environment);

  return copy;
}

export function duplicateWorkspace(workspace: ApiWorkspace, name: string): ApiWorkspace {
  const ids = new Map<string, string>();
  const copy = copyDefinitions(workspace, ids);
  copy.id = crypto.randomUUID();
  copy.name = name;
  const view = copy.view;
  if (view?.current) view.current = ids.get(view.current) ?? '';
  if (view?.activeEnv) view.activeEnv = ids.get(view.activeEnv) ?? '';
  if (view?.tabs) view.tabs = view.tabs.flatMap((id) => ids.get(id) ?? []);
  return copy;
}
