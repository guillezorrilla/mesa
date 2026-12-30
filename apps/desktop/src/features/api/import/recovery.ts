import type { ApiLibrary } from '@mesa/core/browser';
import type { ImportBatch } from './migration';

// Keep only affected definitions. Reports may contain local paths and error messages.
export function checkpoint(revision: number, batch?: ImportBatch): ApiLibrary['importUndo'] {
  const first = batch?.values().next().value;
  if (!batch || !first) return;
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
