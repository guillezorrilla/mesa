import type { ApiImport, ApiImportMember } from '@mesa/core/browser';

export type Preview = ApiImportMember & {
  definition?: string;
  snapshot?: string;
  folder?: string;
  sourceNumber?: number;
  references?: { position: number; kind: string; status: string; file?: number }[];
};

// Group siblings under the first distinct folder. The picker includes a common root.
export function inventoryFiles(files: Preview[]) {
  const paths = files.map(({ file }) => file.split('/').slice(0, -1));
  let depth = 0;
  while (paths[0]?.[depth] && paths.every((parts) => parts[depth] === paths[0]?.[depth])) depth++;
  const sources = new Map<string, number[]>();
  files.forEach(({ data }, i) => {
    for (const [kind, id] of [
      ['Workspace', data?.workspaceId],
      ['Collection', data?.collections[0]?.postmanId],
      ['Environment', data?.environments[0]?.postmanId],
    ]) {
      if (!kind || !id) continue;
      const key = kind + id;
      const matches = sources.get(key);
      if (matches) matches.push(i + 1);
      else sources.set(key, [i + 1]);
    }
  });
  return files.map((entry, i) => ({
    ...entry,
    sourceNumber: i + 1,
    folder: paths[i]?.[depth] ?? paths[i]?.at(-1),
    file: files.length > 1 ? `${i + 1}. ${entry.file}` : entry.file,
    references: entry.data?.references?.map(({ kind, status, postmanId, file }, index) => {
      const key = kind === 'Globals' ? 'Environment' : kind;
      const matches = status === 'Missing' && postmanId ? sources.get(key + postmanId) : undefined;
      const position = index + 1;
      if (!matches) return { position, kind, status, file };
      if (matches.length > 1) return { position, kind, status: 'Multiple files' };
      return { position, kind, status: 'In export', file: matches[0] };
    }),
  }));
}

export function requestOutcomes(
  item: ApiImport['collections'][number],
  included: Set<string> | undefined,
  skip: boolean,
) {
  return item.requests.map((r, index) => ({
    position: index + 1,
    status: skip || (included && !included.has(r.id)) ? 'Skipped' : 'Imported',
    authorization: r.auth === 'blocked' ? 'Requires access' : undefined,
    script: r.requiresScript
      ? 'Unsupported'
      : r.runnerHooks || r.checks?.length
        ? 'Converted to native operations'
        : undefined,
  }));
}
