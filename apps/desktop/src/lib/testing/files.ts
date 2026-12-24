import type { FileEntry } from '@mesa/core';
import { envelope } from './replies';

/**
 * What `files list` answers over a checkout that holds `entries`: the folders asked for, or the
 * files whose path holds the filter.
 */
export const fileListing =
  (entries: () => readonly FileEntry[], path = '/src/lantern-cove') =>
  (args: string[]) => {
    const checkout = { project: 'lantern-cove', path, registered: true };
    const filter = args.find((arg) => arg.startsWith('--filter='))?.slice('--filter='.length);
    const found = { checkout, gitDir: `${path}/.git` };
    if (filter !== undefined)
      return envelope({
        ...found,
        entries: entries().filter((entry) => entry.kind === 'file' && entry.path.includes(filter)),
        truncated: false,
      });
    const inside = (folder: string) =>
      entries().filter(
        (entry) => entry.path.slice(0, Math.max(entry.path.lastIndexOf('/'), 0)) === folder,
      );
    const folders = args.slice(args.indexOf('--') + 2);
    return envelope({
      ...found,
      folders: folders.map((folder) => ({ path: folder, entries: inside(folder) })),
    });
  };

/** What `files show` answers of any file: that it is text. */
export const shownAsText = (args: string[]) =>
  envelope({
    checkout: { project: 'lantern-cove', path: '/src/lantern-cove', registered: true },
    path: args.at(-1),
    kind: 'text',
    type: 'text/plain',
    size: 1,
  });
