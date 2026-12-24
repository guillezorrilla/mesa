import type { GitGraphCommit } from '@mesa/core';
import { useState } from 'react';
import { said, useToast } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import type { CommitAction } from './commitActions';

const COMMANDS = {
  checkout: 'git.checkout',
  cherryPick: 'git.cherryPick',
  revert: 'git.revert',
} as const;
const DONE = { checkout: 'Checked out', cherryPick: 'Cherry-picked', revert: 'Reverted' } as const;

/** A commit's actions on one checkout: each waits in `asked` for a yes, then runs and says so. */
export function useCommitActions(
  target: { project: string; checkout?: string },
  on: {
    changed: () => void;
    /** The action stopped on conflicts. */
    conflicts: () => void;
  },
) {
  const [asked, setAsked] = useState<{ action: CommitAction; commit: GitGraphCommit }>();
  const run = useRun();
  const { acting, act } = useAct();
  const toast = useToast();
  const { clipboard } = usePlatform();
  const start = (branch: string) =>
    act(async () => {
      if (!asked) return undefined;
      const { action, commit } = asked;
      const short = commit.oid.slice(0, 7);
      if (action === 'branch') {
        const made = await run('git.branchCreate', { ...target, name: branch, base: commit.oid });
        if (!made) return undefined;
        setAsked(undefined);
        on.changed();
        return said(`Created ${branch} at ${short}`, made);
      }
      const done = await run(COMMANDS[action], { ...target, commit: commit.oid });
      setAsked(undefined);
      if (!done) return undefined;
      on.changed();
      if (!done.conflicts) return said(`${DONE[action]} ${short}`, done);
      on.conflicts();
      return { text: `${short} conflicts with what is here: resolve it in Changes`, tone: 'alert' };
    });
  return {
    asked,
    ask: (action: CommitAction, commit: GitGraphCommit) => setAsked({ action, commit }),
    cancel: () => setAsked(undefined),
    acting,
    /** Does what was asked; `branch` names the one to create. */
    start: (branch: string) => void start(branch),
    copy: (commit: GitGraphCommit) =>
      void clipboard.write(commit.oid).then(
        () => toast(`Copied ${commit.oid.slice(0, 7)}`, 'confirmation'),
        (error: unknown) => toast(`Could not copy the hash: ${String(error)}`, 'alert'),
      ),
  };
}

export type CommitActions = ReturnType<typeof useCommitActions>;
