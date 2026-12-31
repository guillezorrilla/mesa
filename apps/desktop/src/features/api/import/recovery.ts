import type { ApiLibrary, ApiWorkspace } from '@mesa/core/browser';
import type { ImportBatch } from './migration';

// Keep only affected definitions. Reports may contain local paths and error messages.
export function checkpoint(
  revision: number,
  batch: ImportBatch | undefined,
  saving: ApiWorkspace[],
): ApiLibrary['importUndo'] {
  const first = batch?.values().next().value;
  if (!batch || !first) return;
  // Saving one request can leave the import itself unsaved, with nothing yet to undo.
  const has = (kept: { id: string }[], items: { id: string }[]) =>
    items.every((item) => kept.some(({ id }) => id === item.id));
  const kept = Array.from(batch.values()).every(({ workspace: { id }, draft }) => {
    const now = saving.find((workspace) => workspace.id === id);
    return (
      now && has(now.collections, draft.collections) && has(now.environments, draft.environments)
    );
  });
  if (!kept) return;
  const destinations = Array.from(batch.values(), ({ workspace, draft, appliedView }) => {
    const { id, name, view } = workspace;
    const collections = new Set(draft.collections.map((item) => item.id));
    const environments = new Set(draft.environments.map((item) => item.id));
    return {
      before: {
        id,
        name,
        collections: workspace.collections.filter((item) => collections.has(item.id)),
        environments: workspace.environments.filter((item) => environments.has(item.id)),
      },
      draft: { id, name, collections: draft.collections, environments: draft.environments },
      previousView: view,
      appliedView,
    };
  });
  return { revision, counts: first.report.counts, destinations };
}

export function reopen({ revision, importUndo }: ApiLibrary): ImportBatch[] {
  if (!importUndo || importUndo.revision !== revision) return [];
  const batch: ImportBatch = new Map();
  for (const { before, draft, previousView, appliedView } of importUndo.destinations) {
    if (batch.has(before.id) || before.id !== draft.id) return [];
    batch.set(before.id, {
      workspace: { ...before, view: previousView },
      draft: { collections: draft.collections, environments: draft.environments, warnings: [] },
      appliedView,
      report: { counts: importUndo.counts, details: [], entries: [] },
    });
  }
  return [batch];
}
