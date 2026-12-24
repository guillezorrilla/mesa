import type { GitComparison, GitGraphCommit } from '@mesa/core';
import { useState } from 'react';
import { useCommand, useRun } from '@/lib/calls/useCommand';

/** A checkout's commits, of one branch or all, and the two refs compared: typed, or a picked commit's. */
export function useGitHistory(target: { project: string; checkout?: string }) {
  const [branch, setBranch] = useState('');
  const [base, setBase] = useState('');
  const [head, setHead] = useState('');
  const [shown, setShown] = useState<{ comparison: GitComparison; commit?: GitGraphCommit }>();
  const branches = useCommand('git.branches', target);
  const graph = useCommand('git.graph', { ...target, branch: branch || undefined });
  const run = useRun();
  const commits = graph.data?.rows.flatMap((row) => (row.commit ? [row.commit] : [])) ?? [];
  const compare = async (from: string, to: string, commit?: GitGraphCommit) => {
    const comparison = await run('git.compare', { ...target, base: from, head: to });
    if (comparison) setShown({ comparison, commit });
  };
  const select = (commit: GitGraphCommit) => {
    setHead(commit.oid);
    if (shown?.commit?.oid === commit.oid) setShown(undefined);
    else if (commit.parents[0]) void compare(commit.parents[0], commit.oid, commit);
    // The root commit has no parent to compare with.
    else setShown(undefined);
  };
  return {
    branch,
    pickBranch: (name: string) => {
      setBranch(name);
      setShown(undefined);
    },
    branches,
    graph,
    commits,
    base,
    setBase,
    head,
    setHead,
    compare,
    /** The comparison on screen, with its commit when one was picked. */
    shown,
    /** Opens a commit's changes, or closes them when it is open. */
    select,
    close: () => setShown(undefined),
  };
}
