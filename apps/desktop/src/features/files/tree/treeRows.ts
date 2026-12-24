import type { FileEntry, FileListing } from '@mesa/core';

/** One row: `path` is the entry's, or for joined folders the last one's; `name` is what it says. */
export type TreeRow = {
  entry: FileEntry;
  path: string;
  name: string;
  depth: number;
  open: boolean;
};

export const parentOf = (path: string) => path.slice(0, Math.max(path.lastIndexOf('/'), 0));

/** The folders `path` is in, outermost first. */
export const ancestors = (path: string) =>
  path
    .split('/')
    .slice(0, -1)
    .map((_, i, parts) => parts.slice(0, i + 1).join('/'));

/** The folders a row opens and closes: its own, or each of those joined in it. */
export const foldersOf = ({ entry, path }: Pick<TreeRow, 'entry' | 'path'>) => [
  ...ancestors(path).filter((folder) => folder.length >= entry.path.length),
  path,
];

/**
 * The open folders, with those an open one is joined with: a folder left holding one folder alone
 * stays open as the row that is both.
 */
export function withJoined(open: ReadonlySet<string>, listing: FileListing): ReadonlySet<string> {
  const joined = listing.folders
    .flatMap((folder) => folder.entries)
    .flatMap((entry) =>
      entry.joined && open.has(entry.path) ? foldersOf({ entry, path: entry.joined }) : [],
    )
    .filter((folder) => !open.has(folder));
  return joined.length ? new Set([...open, ...joined]) : open;
}

/** The open folders that show: those with none closed above them, the top one (`''`) first. */
export const shownFolders = (open: ReadonlySet<string>) => [
  '',
  ...[...open].filter((folder) => ancestors(folder).every((above) => open.has(above))).sort(),
];

/** The rows of the tree, top to bottom; with `join` a chain of only folders is one row. */
export function treeRows(
  folders: ReadonlyMap<string, readonly FileEntry[]>,
  open: ReadonlySet<string>,
  join: boolean,
): TreeRow[] {
  const inside = (folder: string, depth: number): TreeRow[] =>
    (folders.get(folder) ?? []).flatMap((entry) => {
      const path = (join && entry.joined) || entry.path;
      const row = {
        entry,
        path,
        name: folder ? path.slice(folder.length + 1) : path,
        depth,
        open: open.has(path),
      };
      return [row, ...(entry.kind === 'directory' && row.open ? inside(path, depth + 1) : [])];
    });
  return inside('', 0);
}
