import type { ApiImport, ApiWorkspace } from '@mesa/core/browser';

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

export function applyImport(workspace: ApiWorkspace, draft: ApiImport) {
  return {
    ...workspace,
    collections: apply(workspace.collections, draft.collections),
    environments: apply(workspace.environments, draft.environments),
  };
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
    if (item !== original && JSON.stringify(item) !== JSON.stringify(original)) return;
    imported.delete(item.id);
    const old = previous.get(item.id);
    if (old) restored.push(old);
  }
  if (imported.size) return;
  return restored.every((item, i) => item === before[i]) && restored.length === before.length
    ? before
    : restored;
}

export function restoreImport(before: ApiWorkspace, current: ApiWorkspace, draft: ApiImport) {
  if (current.id !== before.id) return;
  const collections = restore(before.collections, current.collections, draft.collections);
  const environments = restore(before.environments, current.environments, draft.environments);
  if (collections && environments) return { ...current, collections, environments };
}
