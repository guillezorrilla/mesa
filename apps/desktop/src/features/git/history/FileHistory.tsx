import type { GitGraphCommit } from '@mesa/core';
import { GitCommitHorizontal, X } from 'lucide-react';
import type { ReactNode } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ListPane } from '@/components/layout/ListPane';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryState } from '@/components/status/RetryState';
import { WorkingState } from '@/components/status/WorkingState';
import { CutStartText } from '@/components/text/CutStartText';
import { DiffViewMenu } from '../diff/look/DiffViewMenu';
import { useDiffLook } from '../diff/look/useDiffLook';
import type { OpenFile } from '../diff/stack/DiffStack';
import { useCopyHash } from './actions/useCopyHash';
import { baseOf } from './baseOf';
import { CommitList } from './CommitList';
import { CommitTitle } from './CommitTitle';
import { GitComparison } from './GitComparison';
import { useFileCommits } from './useFileCommits';

/** One file's commits in the Git tab, beside what the one picked changed in it. */
export function FileHistory(props: {
  target: { project: string; checkout?: string };
  path: string;
  /** The start of its bar. */
  bar: ReactNode;
  onOpenFile?: OpenFile;
  /** Shows every commit again, `shown` staying picked. */
  onAll: (shown?: GitGraphCommit) => void;
}) {
  const { target, path, onOpenFile } = props;
  const history = useFileCommits(target, path);
  const { look, change } = useDiffLook();
  const { shown } = history;
  const menu = { copy: useCopyHash() };
  return (
    <>
      <div className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-b px-3 py-2">
        {props.bar}
        <span className="ml-auto">
          <DiffViewMenu look={look} layout="side-by-side" onChange={change} />
        </span>
      </div>
      <div className="flex min-h-0 flex-1">
        <ListPane label="Git history" initial={440} ownScroll>
          <div className="flex h-11 items-center gap-1 border-b pr-2 pl-3 text-sm">
            <span className="shrink-0 text-muted-foreground">History of</span>
            <CutStartText text={path} className="font-medium" />
            <IconButton label="Show all commits" icon={X} onClick={() => props.onAll(shown)} />
          </div>
          <section
            data-scroller
            className="min-h-0 flex-1 overflow-y-auto"
            aria-label="File history"
          >
            {shown ? (
              <CommitList
                pages={history.pages}
                graph={false}
                current={shown.oid}
                menu={menu}
                onShow={({ oid }) => history.pick(oid)}
              />
            ) : (
              <div className="grid h-full">
                {history.error ? (
                  <RetryState
                    title="The history could not be read"
                    message={history.error.message}
                    onRetry={history.refresh}
                  />
                ) : history.read ? (
                  <CenteredState
                    icon={GitCommitHorizontal}
                    title="No commit holds this file yet"
                    message="Its first commit shows here."
                  />
                ) : (
                  <WorkingState>Reading the commits</WorkingState>
                )}
              </div>
            )}
          </section>
        </ListPane>
        {shown && (
          <GitComparison
            key={shown.oid}
            target={target}
            base={baseOf(shown)}
            head={shown.oid}
            paths={history.paths}
            look={look}
            // Under the name it has now, whatever this commit calls it.
            onOpenFile={onOpenFile && ((file, event) => onOpenFile({ ...file, path }, event))}
            title={<CommitTitle commit={shown} menu={menu} />}
          />
        )}
      </div>
    </>
  );
}
