import type { FileEntry, TextHit } from '@mesa/core';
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

const lanternCove = { project: 'lantern-cove', path: '/src/lantern-cove', registered: true };

/** What `files find` answers over `paths`: those that hold the query, its `:line` apart. */
export const filesFound =
  (...paths: string[]) =>
  (args: string[]) => {
    const query = args.at(-1) ?? '';
    const [name = '', line] = query.split(':');
    const hits = paths
      .filter((path) => path.includes(name))
      .map((path) => {
        const at = path.indexOf(name);
        return { path, ranges: name ? [[at, at + name.length]] : [] };
      });
    return envelope({
      checkout: lanternCove,
      query,
      ...(line ? { line: Number(line) } : {}),
      hits,
      truncated: false,
    });
  };

/** What `files search` answers: `hits` in the one file at `path`. */
export const textFound = (path: string, ...hits: TextHit[]) =>
  envelope({
    checkout: lanternCove,
    query: '',
    files: hits.length ? [{ path, hits }] : [],
    total: hits.length,
    cut: 0,
  });

/** What `files show` answers of any file: that it is text. */
export const shownAsText = (args: string[]) =>
  envelope({
    checkout: lanternCove,
    path: args.at(-1),
    kind: 'text',
    type: 'text/plain',
    size: 1,
  });
