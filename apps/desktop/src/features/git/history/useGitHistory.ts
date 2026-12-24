import type { GitGraphCommit } from '@mesa/core';
import { useEffect, useEffectEvent, useState } from 'react';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { useDebouncedValue } from '@/lib/time/useDebouncedValue';
import { usePages } from './usePages';

const commitsOf = (graph: { rows: { commit?: GitGraphCommit }[]; more: boolean }) => ({
  commits: graph.rows.flatMap((row) => (row.commit ? [row.commit] : [])),
  more: graph.more,
});

/** A checkout's commits, of one branch or all, read again on a new `revision`, and what is searched for. */
export function useGitHistory(target: { project: string; checkout?: string }, revision: number) {
  const [branch, setBranch] = useState('');
  const [typed, setTyped] = useState('');
  const search = useDebouncedValue(typed.trim(), 250);
  const branches = useCommand('git.branches', target);
  const read = { ...target, branch: branch || undefined };
  const graph = useCommand('git.graph', read);
  const run = useRun();
  const pages = usePages(graph.data && commitsOf(graph.data), graph.data, async (skip) => {
    const page = await run('git.graph', { ...read, skip });
    return page && commitsOf(page);
  });
  const refresh = () => {
    void graph.refresh();
    void branches.refresh();
  };
  const readAgain = useEffectEvent(refresh);
  useEffect(() => {
    if (revision) readAgain();
  }, [revision]);
  return { branch, setBranch, branches, typed, setTyped, search, graph, pages, refresh };
}
