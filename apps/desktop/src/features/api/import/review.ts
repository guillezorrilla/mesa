import type { ApiCollection, ApiEnvironment, ApiImport, ApiWorkspace } from '@mesa/core/browser';

export type Preview = {
  file: string;
  data?: ApiImport;
  error?: string;
  definition?: string;
  snapshot?: string;
};

export function review(files: Preview[], workspace: ApiWorkspace, skipped: string[]) {
  const draft: ApiImport = { collections: [], environments: [], warnings: [] };
  const conflicts: string[] = [];
  const names = (kind: 'collections' | 'environments') => {
    const seen = new Set(workspace[kind].map((item) => item.name.trim()));
    // A copy must not take the original name of a later file.
    const reserved = new Set(seen);
    for (const { data } of files) {
      for (const item of data?.[kind] ?? []) reserved.add(item.name.trim() || 'Untitled');
    }
    return (base: string) => {
      let name = base;
      if (seen.has(base)) {
        for (let i = 2; reserved.has(name); i++) name = `${base} (${i})`;
        reserved.add(name);
      }
      seen.add(base);
      return name;
    };
  };
  const collectionName = names('collections');
  const environmentName = names('environments');
  const groups = files.map(({ file, data, error }) => {
    const warnings = data?.warnings ?? [];
    draft.warnings.push(...warnings);
    const items: (ApiCollection | ApiEnvironment)[] = data
      ? [...data.collections, ...data.environments]
      : [];
    const rows = items.map((item) => {
      const base = item.name.trim() || 'Untitled';
      const name = 'requests' in item ? collectionName(base) : environmentName(base);
      const conflict = name !== base;
      if (conflict) conflicts.push(item.id);
      const selectable = conflict || !!data?.handoff;
      const skip = selectable && skipped.includes(item.id);
      if (!skip) {
        if ('requests' in item) draft.collections.push({ ...item, name });
        else draft.environments.push({ ...item, name });
      }
      return { item, base, name, conflict, selectable, skip };
    });
    return { file, rows, warnings, error, data };
  });
  return { draft, groups, conflicts, failed: files.filter((f) => f.error).length };
}
