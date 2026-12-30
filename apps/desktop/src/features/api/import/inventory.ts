import type { ApiCollection, ApiImport, ApiImportMember } from '@mesa/core/browser';

export type Preview = ApiImportMember & {
  definition?: string;
  snapshot?: string;
  /** A handoff's collections at the revision both copies started from. */
  base?: ApiCollection[];
  folder?: string;
  sourceNumber?: number;
  references?: { position: number; kind: string; status: string; file?: number }[];
};

// Group siblings under the first distinct folder. The picker includes a common root.
export function inventoryFiles(files: Preview[]) {
  const paths = files.map(({ file }) => file.split('/').slice(0, -1));
  let depth = 0;
  while (paths[0]?.[depth] && paths.every((parts) => parts[depth] === paths[0]?.[depth])) depth++;
  return files.map((entry, i) => ({
    ...entry,
    sourceNumber: i + 1,
    folder: paths[i]?.[depth] ?? paths[i]?.at(-1),
    file: files.length > 1 ? `${i + 1}. ${entry.file}` : entry.file,
    references: entry.data?.references?.map(({ kind, status, file }, index) => ({
      position: index + 1,
      kind,
      status,
      file,
    })),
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
