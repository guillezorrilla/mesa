import type { HunkPick } from '@mesa/core';
import { useEffect, useEffectEvent } from 'react';
import { warningOf } from '@/components/status/Toast';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { type DiffFile, pathsOf } from '../diff/diffFiles';
import type { HunkAction } from '../diff/lines/HunkBar';
import type { DiffLook } from '../diff/look/diffLook';
import type { useGitChanges } from './useGitChanges';

/**
 * The lines of a checkout's uncommitted changes, staged and not, read again when they change, and
 * what stages or unstages one hunk of them.
 */
export function useGitWork(
  target: { project: string; checkout?: string },
  { revision, acting, act, changed }: ReturnType<typeof useGitChanges>,
  look: DiffLook,
) {
  const { ignoreSpace } = look;
  const how = { full: !look.collapse, ignoreSpace };
  const staged = useCommand('git.diff', { ...target, staged: true, ...how });
  const unstaged = useCommand('git.diff', { ...target, untracked: true, ...how });
  const readAgain = useEffectEvent(() => {
    void staged.refresh();
    void unstaged.refresh();
  });
  useEffect(() => {
    if (revision) readAgain();
  }, [revision]);
  const run = useRun();
  const isStaged = (file: DiffFile) => file.key.startsWith('staged:');
  const pick = (file: DiffFile, hunk: HunkPick) =>
    act(async () => {
      const { path } = file;
      const done = await run(isStaged(file) ? 'git.unstage' : 'git.stage', {
        ...target,
        path,
        hunk,
      });
      await changed();
      return warningOf(done);
    });
  return {
    /** Both patches, once both are read. */
    patches:
      staged.data && unstaged.data
        ? { staged: staged.data.rows, unstaged: unstaged.data.rows }
        : undefined,
    omitted: unstaged.data?.omitted ?? 0,
    error: staged.error ?? unstaged.error,
    hunksOf: (file: DiffFile): HunkAction | undefined =>
      // A file Git does not track, or in conflict, has no hunks to pick.
      file.status === '?' || file.status === 'U'
        ? undefined
        : {
            staged: isStaged(file),
            busy: acting,
            onPick: (hunk) => void pick(file, hunk),
          },
    imageOf: (file: DiffFile) =>
      isStaged(file)
        ? { ...target, before: 'HEAD', after: ':index' }
        : { ...target, before: ':index' },
    readWhole: async (file: DiffFile) =>
      (
        await run('git.diff', {
          ...target,
          paths: pathsOf(file),
          staged: isStaged(file),
          full: true,
          ignoreSpace,
        })
      )?.rows,
  };
}
