import { useState } from 'react';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { usePages } from './usePages';

/** The commits that touched the file at `path`, through its renames, and the one shown: the newest first. */
export function useFileCommits(target: { project: string; checkout?: string }, path: string) {
  const read = { ...target, path };
  const log = useCommand('git.log', read);
  const run = useRun();
  const pages = usePages(log.data, log.data, (skip) => run('git.log', { ...read, skip }));
  const [picked, setPicked] = useState<string>();
  const at = Math.max(
    pages.commits.findIndex(({ oid }) => oid === picked),
    0,
  );
  // The older commit has the name before a rename, without which the file would read as all new.
  const names = pages.commits.slice(at, at + 2).map((commit) => commit.path ?? path);
  return {
    pages,
    read: log.data !== undefined,
    error: log.error,
    refresh: log.refresh,
    shown: pages.commits[at],
    paths: [...new Set(names)],
    pick: setPicked,
  };
}
