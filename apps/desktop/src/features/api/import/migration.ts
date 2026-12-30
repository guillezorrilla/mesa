import type { ApiCollection, ApiWorkspace } from '@mesa/core/browser';
import type { Migration } from './review';

type View = ApiWorkspace['view'];
export type ImportBatch = Map<string, Migration & { appliedView: View }>;

// A partial undo can keep other edits, including a route removed since the import.
export function validView(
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

type Item = { id: string };

function apply<T extends Item>(local: T[], incoming: T[]) {
  if (!incoming.length) return local;
  const pending = new Map(incoming.map((item) => [item.id, item]));
  const updated = local.map((item) => {
    const replacement = pending.get(item.id);
    pending.delete(item.id);
    return replacement ?? item;
  });
  return [...updated, ...pending.values()];
}

// Build the full batch before publishing any workspace or receipt.
export function applyImport(
  workspaces: ApiWorkspace[],
  entries: Migration[],
  source?: ApiCollection['source'],
) {
  const destinations = new Map(workspaces.map((w) => [w.id, w]));
  const batch: ImportBatch = new Map();
  for (const entry of entries) {
    const { id } = entry.workspace;
    const workspace = destinations.get(id);
    if (
      !workspace ||
      workspace.archived ||
      batch.has(id) ||
      workspace.collections !== entry.workspace.collections ||
      workspace.environments !== entry.workspace.environments
    )
      return;
    // A merge into a saved collection keeps where that collection came from.
    const known = new Set(workspace.collections.map((c) => c.id));
    const draft = source
      ? {
          ...entry.draft,
          collections: entry.draft.collections.map((c) => (known.has(c.id) ? c : { ...c, source })),
        }
      : entry.draft;
    const next = {
      ...workspace,
      collections: apply(workspace.collections, draft.collections),
      environments: apply(workspace.environments, draft.environments),
    };
    next.view = validView(next, {
      ...workspace.view,
      current: draft.collections[0]?.id ?? draft.environments[0]?.id ?? '',
    });
    batch.set(id, { workspace, draft, report: entry.report, appliedView: next.view });
    destinations.set(id, next);
  }
  return { batch, workspaces: [...destinations.values()] };
}

// Another undo can restore the same values with different object identities.
function same(a: unknown, b: unknown) {
  return a === b || JSON.stringify(a) === JSON.stringify(b);
}

// Revert just this import. Never erase a subsequent edit, even after a save.
function restore<T extends Item>(before: T[], current: T[], incoming: T[]) {
  if (!incoming.length) return current;
  const imported = new Map(incoming.map((item) => [item.id, item]));
  const previous = new Map(before.map((item) => [item.id, item]));
  const restored: T[] = [];
  for (const item of current) {
    const original = imported.get(item.id);
    if (!original) {
      restored.push(item);
      continue;
    }
    if (!same(item, original)) return;
    imported.delete(item.id);
    const old = previous.get(item.id);
    if (old) restored.push(old);
  }
  if (imported.size) return;
  return restored.every((item, i) => item === before[i]) && restored.length === before.length
    ? before
    : restored;
}

export function restoreImport(workspaces: ApiWorkspace[], batch: ImportBatch) {
  const destinations = new Map(workspaces.map((w) => [w.id, w]));
  for (const [id, { workspace: before, draft, appliedView }] of batch) {
    const current = destinations.get(id);
    if (!current) return;
    const collections = restore(before.collections, current.collections, draft.collections);
    const environments = restore(before.environments, current.environments, draft.environments);
    if (!collections || !environments) return;
    const next = { ...current, collections, environments };
    // Restore only the navigation the import changed. Keep later selections and tabs.
    const view = current.view;
    next.view = validView(
      next,
      same(view, appliedView)
        ? before.view
        : {
            current: view?.current === appliedView?.current ? before.view?.current : view?.current,
            activeEnv:
              view?.activeEnv === appliedView?.activeEnv ? before.view?.activeEnv : view?.activeEnv,
            tabs: same(view?.tabs, appliedView?.tabs) ? before.view?.tabs : view?.tabs,
          },
    );
    destinations.set(id, next);
  }
  return [...destinations.values()];
}
