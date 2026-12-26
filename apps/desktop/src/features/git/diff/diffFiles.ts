import type { DiffRow } from '@mesa/core';
import { changeCount } from './lines/diffPieces';
import { patchFiles } from './patchFiles';

export type DiffFile = {
  /** Names it among the files shown with it: its path, unless a path can show twice. */
  key: string;
  path: string;
  /** What a rename moved it from. */
  oldPath?: string;
  /** `?`: new, and not in Git yet; `U`: in conflict. Only the Git tab knows these two. */
  status: 'A' | 'M' | 'D' | 'R' | '?' | 'U';
  added: number;
  removed: number;
  /** Where an editor opens the file: its first changed line, or where a removal was. */
  firstLine?: number;
  /** Its runs of changed lines. */
  changes: number;
  /** What it is a change of, by the hashes Git gives both sides: another change has another mark. */
  mark: string;
  rows: DiffRow[];
};

/** The paths Git needs to read this file's diff alone: a rename's old one too, or it reads as all new. */
export const pathsOf = ({ oldPath, path }: DiffFile) => (oldPath ? [oldPath, path] : [path]);

/** A short mark of `rows`' text, for a new file, which Git has no hash of yet. */
const hashOf = (rows: readonly DiffRow[]) => {
  let hash = 0;
  for (const { right } of rows)
    for (let i = 0; i <= right.length; i++) hash = (hash * 31 + (right.charCodeAt(i) || 10)) | 0;
  return String(hash);
};

const STATUS: [RegExp, DiffFile['status']][] = [
  [/^new file mode/, 'A'],
  [/^deleted file mode/, 'D'],
  [/^rename from/, 'R'],
];

/** A whole patch's files, each with its status letter and added and removed line counts. */
export function diffFiles(rows: DiffRow[]): DiffFile[] {
  return patchFiles(rows).map(({ path, rows }) => {
    const meta = rows.filter((row) => row.kind === 'meta').map((row) => row.left);
    const changes = rows.filter((row) => row.kind === 'change');
    const oldPath = meta.find((line) => line.startsWith('rename from '))?.slice(12);
    return {
      key: path,
      path,
      ...(oldPath ? { oldPath } : {}),
      status: STATUS.find(([pattern]) => meta.some((line) => pattern.test(line)))?.[1] ?? 'M',
      added: changes.filter((row) => row.newLine !== undefined).length,
      removed: changes.filter((row) => row.oldLine !== undefined).length,
      firstLine: changes[0]?.newLine ?? changes[0]?.oldLine,
      changes: changeCount(rows),
      mark: meta.some((line) => line.startsWith('index '))
        ? meta.filter((line) => !/^(@@|---|\+\+\+)/.test(line)).join('\n')
        : hashOf(rows),
      rows,
    };
  });
}
