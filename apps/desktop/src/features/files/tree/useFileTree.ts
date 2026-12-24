import type { FileEntry, FileListing, FileMatches } from '@mesa/core';
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { oneAtATime } from '@/lib/calls/oneAtATime';
import { type CommandError, useLook, useNewFailureAlert } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';
import { useKept } from '@/lib/keptValue';
import { useDebouncedValue } from '@/lib/time/useDebouncedValue';
import { useToggleSet } from '@/lib/useToggleSet';
import {
  ancestors,
  foldersOf,
  parentOf,
  shownFolders,
  type TreeRow,
  treeRows,
  withJoined,
} from './treeRows';

/**
 * A checkout's file tree: the entries of its open folders, or with a filter the files that
 * fit it, best first. It reads again when something changes on the disk in what it shows or in Git's index,
 * on a hook event, and when `revision` rises, one read at a time.
 */
export function useFileTree(props: { project: string; checkout: string; revision: number }) {
  const { project, checkout } = props;
  const { files } = usePlatform();
  const look = useLook();
  const alertNew = useNewFailureAlert(JSON.stringify(['files.list', project, checkout]));
  const [open, , setOpen] = useToggleSet();
  const [keptJoin, keepJoin] = useKept('mesa.files.joinFolders');
  const join = keptJoin !== 'off';
  const [listing, setListing] = useState<FileListing>();
  const [error, setError] = useState<CommandError>();
  const [filter, setFilter] = useState('');
  const [matches, setMatches] = useState<FileMatches & { filter: string }>();
  // `path:line` filters by its path.
  const typed = filter.split(':')[0]?.trim() ?? '';
  const settled = useDebouncedValue(typed, 150);
  const wanted = typed && settled;
  const folders = shownFolders(open);

  // What the next read asks for, which may start well after the render that asked.
  const latest = useRef({ look, alertNew, project, checkout, wanted, folders, join });
  useLayoutEffect(() => {
    latest.current = { look, alertNew, project, checkout, wanted, folders, join };
  });
  const pace = useRef({ ended: 0, took: 0 });
  const [refresh] = useState(() =>
    oneAtATime(async () => {
      const began = performance.now();
      const { look, alertNew, project, checkout, wanted, folders, join } = latest.current;
      const where = { project, checkout: checkout || undefined };
      const read = wanted
        ? await look('files.filter', { ...where, filter: wanted })
        : await look('files.list', { ...where, folders });
      const ended = performance.now();
      pace.current = { ended, took: ended - began };
      setError(read.ok ? undefined : read.error);
      alertNew(read.ok ? undefined : read.error, true);
      if (!read.ok) return;
      const { data } = read;
      if ('folders' in data) {
        setListing((last) => (JSON.stringify(last) === JSON.stringify(data) ? last : data));
        if (join) setOpen((last) => withJoined(last, data));
      } else setMatches({ ...data, filter: wanted });
    }),
  );
  // Only a change below a closed folder needs these, so a slow repository is read less often for
  // them, and once more after the last.
  const later = useRef<number>(undefined);
  useSessionEvents(() => {
    if (later.current !== undefined) return;
    const { ended, took } = pace.current;
    const wait = ended + took * 10 - performance.now();
    if (wait <= 0) void refresh();
    else
      later.current = window.setTimeout(() => {
        later.current = undefined;
        void refresh();
      }, wait);
  });
  useEffect(
    () => () => {
      window.clearTimeout(later.current);
      later.current = undefined;
    },
    [],
  );
  const asked = JSON.stringify([wanted, folders, props.revision]);
  const read = useRef(asked);
  useEffect(() => {
    if (read.current === asked) return;
    read.current = asked;
    void refresh();
  }, [asked, refresh]);

  const shown = typed ? matches : listing;
  const watched =
    shown &&
    JSON.stringify([
      shown.gitDir,
      ...[
        ...new Set(
          'folders' in shown
            ? shown.folders.map((folder) => folder.path)
            : ['', ...shown.entries.map((entry) => parentOf(entry.path))],
        ),
      ].map((folder) => (folder ? `${shown.checkout.path}/${folder}` : shown.checkout.path)),
    ]);
  useEffect(() => {
    if (!watched) return;
    let active = true;
    let stop: (() => void) | undefined;
    files
      .onChanged(JSON.parse(watched), () => {
        if (active) void refresh();
      })
      .then(
        (unwatch) => {
          if (active) stop = unwatch;
          else unwatch();
        },
        // Unwatched, it still follows the hook events and the timer.
        () => {},
      );
    return () => {
      active = false;
      stop?.();
    };
  }, [watched, files, refresh]);

  // The same rows until what they show changes, for the memoized FileRow.
  const rows = useMemo(
    () =>
      typed
        ? (matches?.entries ?? []).map(
            (entry): TreeRow => ({
              entry,
              path: entry.path,
              name: entry.path,
              depth: 0,
              open: false,
            }),
          )
        : treeRows(
            new Map(listing?.folders.map((folder) => [folder.path, folder.entries])),
            open,
            join,
          ),
    [typed, matches, listing, open, join],
  );
  return {
    rows,
    error,
    /** Where the checkout is on the disk, once read. */
    root: listing?.checkout.path ?? matches?.checkout.path,
    /** What is asked for has not been answered yet. */
    reading: !error && (typed ? matches?.filter !== typed : !listing),
    truncated: Boolean(typed && matches?.truncated),
    filter,
    setFilter,
    join,
    toggleJoin: () => {
      keepJoin(join ? 'off' : undefined);
      if (!join && listing) setOpen((last) => withJoined(last, listing));
    },
    refresh,
    toggle: (row: TreeRow) =>
      setOpen((last) => {
        const next = new Set(last);
        for (const folder of foldersOf(row)) row.open ? next.delete(folder) : next.add(folder);
        return next;
      }),
    /** Opens the folders on the way to `path`, and leaves the filter. */
    openTo: (path: string) => {
      setFilter('');
      setOpen((last) => new Set([...last, ...ancestors(path)]));
    },
    /** A renamed folder, and those in it, stay open under the new name. */
    moved: (from: string, to: string) =>
      setOpen(
        (last) =>
          new Set(
            [...last].map((folder) =>
              folder === from || folder.startsWith(`${from}/`)
                ? to + folder.slice(from.length)
                : folder,
            ),
          ),
      ),
    /** The first file the filter finds, asked for now: Enter does not wait for the typing to settle. */
    first: async (): Promise<FileEntry | undefined> => {
      const found = await look('files.filter', {
        project,
        checkout: checkout || undefined,
        filter: typed,
      });
      return found.ok ? found.data.entries.find((entry) => entry.status !== 'deleted') : undefined;
    },
  };
}
export type FileTreeState = ReturnType<typeof useFileTree>;
