import type { GitGraphCommit } from '@mesa/core';
import type { ReactNode } from 'react';
import { Muted } from '@/components/text/Muted';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import type { CommitMenu } from './actions/CommitMenuItems';
import { CommitList } from './CommitList';
import { usePages } from './usePages';

/** The commits whose message, author or files hold `search`, newest first. */
export function FoundCommits(props: {
  target: { project: string; checkout?: string };
  search: string;
  current?: string;
  menu: CommitMenu;
  onShow: (commit: GitGraphCommit) => void;
}): ReactNode {
  const read = { ...props.target, search: props.search };
  const found = useCommand('git.log', read);
  const run = useRun();
  const pages = usePages(found.data, found.data, (skip) => run('git.log', { ...read, skip }));
  if (!found.data)
    return (
      <Muted className="p-4">
        {found.error ? `Could not search: ${found.error.message}` : 'Searching...'}
      </Muted>
    );
  if (!pages.commits.length) return <Muted className="p-4">No commit matches.</Muted>;
  return (
    <CommitList
      pages={pages}
      graph={false}
      current={props.current}
      menu={props.menu}
      onShow={props.onShow}
    />
  );
}
