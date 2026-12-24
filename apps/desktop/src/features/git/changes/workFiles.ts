import type { DiffRow } from '@mesa/core';
import { type DiffFile, diffFiles } from '../diff/diffFiles';
import type { GitEntry } from './gitChanges';

const STATUSES = ['A', 'M', 'D', 'R', '?', 'U'] as const;

/**
 * The listed changes as the files of one diff, what is staged from Git's staged patch and the rest
 * from the other; one that neither patch has (its lines not read yet, or left out) has no lines.
 */
export function workFiles(
  entries: readonly GitEntry[],
  patches: { staged: DiffRow[]; unstaged: DiffRow[] },
): DiffFile[] {
  const byPath = (rows: DiffRow[]) => new Map(diffFiles(rows).map((file) => [file.path, file]));
  const [staged, unstaged] = [byPath(patches.staged), byPath(patches.unstaged)];
  return entries.map(({ key, path, change, staged: isStaged, code }) => {
    const file = (isStaged ? staged : unstaged).get(path);
    const status = STATUSES.find((each) => each === code) ?? 'M';
    return {
      ...(file ?? { path, added: 0, removed: 0, changes: 0, mark: '', rows: [] }),
      ...(change.oldPath && isStaged ? { oldPath: change.oldPath } : {}),
      key,
      status,
    };
  });
}
