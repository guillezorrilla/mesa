import { useState } from 'react';
import { said, warningOf } from '@/components/status/Toast';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useCommand, useRun } from '@/lib/calls/useCommand';
import { useHookFix } from './useHookFix';

/**
 * One checkout's Git status and what the Status view does to it: stage, unstage, commit, and write
 * a commit message. `revision` counts the changes, for what reads the checkout again after one.
 */
export function useGitChanges(
  target: { project: string; checkout?: string },
  onChanged?: () => void,
) {
  const [revision, setRevision] = useState(0);
  const run = useRun();
  const { acting, act } = useAct();
  const status = useCommand('git.status', target);
  const changed = async () => {
    await status.refresh();
    setRevision((last) => last + 1);
    onChanged?.();
  };
  const changeIndex = (action: 'stage' | 'unstage', paths: string[]) =>
    act(async () => {
      let result: Awaited<ReturnType<typeof run<'git.stage'>>>;
      // shortcut: one call per path; core takes only literal file paths, never the whole tree;
      // a list of paths in core when staging many files is slow.
      for (const path of paths) {
        result = await run(action === 'stage' ? 'git.stage' : 'git.unstage', { ...target, path });
        if (!result) break;
      }
      await changed();
      if (!result) return undefined;
      return warningOf(result);
    });
  const call = useCall();
  const commitFailed = useHookFix(target, status.data?.hooks?.preCommit ?? false);
  const commit = async (message: string) => {
    let done = false;
    await act(async () => {
      const committed = await call('git.commit', { ...target, message });
      if (!committed.ok) {
        commitFailed(committed.error.message);
        return undefined;
      }
      const result = committed.data;
      done = true;
      await changed();
      return said(`Committed ${result.oid.slice(0, 7)}`, result);
    });
    return done;
  };
  return {
    status,
    revision,
    acting,
    act,
    /** Reads the status again, after a change or when asked to. */
    changed,
    changeIndex,
    commit,
    generate: async () => (await run('git.message', target))?.message,
  };
}
