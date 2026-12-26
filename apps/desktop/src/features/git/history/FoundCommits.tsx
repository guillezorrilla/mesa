import type { GitGraphCommit } from '@mesa/core';
import { SearchX } from 'lucide-react';
import type { ReactNode } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryState } from '@/components/status/RetryState';
import { WorkingState } from '@/components/status/WorkingState';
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
      <div className="grid h-full">
        {found.error ? (
          <RetryState
            title="The history could not be searched"
            message={found.error.message}
            onRetry={found.refresh}
          />
        ) : (
          <WorkingState>Searching</WorkingState>
        )}
      </div>
    );
  if (!pages.commits.length)
    return (
      <div className="grid h-full">
        <CenteredState
          icon={SearchX}
          title="No commit matches"
          message="Try a word of its message, its author or a path."
        />
      </div>
    );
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
