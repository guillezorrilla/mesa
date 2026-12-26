import type { GitGraphCommit } from '@mesa/core';
import { ChartNoAxesColumn, GitCommitHorizontal, GitCompareArrows } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { IconButton } from '@/components/controls/IconButton';
import { ListPane } from '@/components/layout/ListPane';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryState } from '@/components/status/RetryState';
import { WorkingState } from '@/components/status/WorkingState';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { DiffViewMenu } from '../diff/look/DiffViewMenu';
import { useDiffLook } from '../diff/look/useDiffLook';
import type { OpenFile } from '../diff/stack/DiffStack';
import { CommitActionDialog } from './actions/CommitActionDialog';
import { useCommitActions } from './actions/useCommitActions';
import { baseOf } from './baseOf';
import { CommitList } from './CommitList';
import { CommitTitle } from './CommitTitle';
import { CompareForm } from './CompareForm';
import { FoundCommits } from './FoundCommits';
import { GitComparison } from './GitComparison';
import { GitInsight } from './GitInsight';
import { useGitHistory } from './useGitHistory';

/** The Git tab's History: the drawn commits, searched or not, beside the changes of the one picked. */
export function GitHistory(props: {
  target: { project: string; checkout?: string };
  /** Counts what changed in the checkout: a new one reads the commits again. */
  revision: number;
  /** The start of its bar. */
  bar: ReactNode;
  /** The commit shown; none: the newest. */
  commit?: GitGraphCommit;
  onCommit: (commit: GitGraphCommit) => void;
  onOpenFile?: OpenFile;
  onChanged: () => void;
  /** A commit's action stopped on conflicts. */
  onConflicts: () => void;
}) {
  const { target } = props;
  const [panel, setPanel] = useState<'compare' | 'insight'>();
  const [refs, setRefs] = useState<{ base: string; head: string }>();
  const history = useGitHistory(target, props.revision);
  const { graph, pages, branches } = history;
  const { look, change } = useDiffLook();
  const actions = useCommitActions(target, {
    changed: props.onChanged,
    conflicts: props.onConflicts,
  });
  const commit = props.commit ?? pages.commits[0];
  // A review session's checkout is not to change under it.
  const menu = {
    ask: graph.data && !graph.data.reviewed ? actions.ask : undefined,
    copy: actions.copy,
  };
  const show = (picked: GitGraphCommit) => {
    setRefs(undefined);
    props.onCommit(picked);
  };
  const toggle = (name: 'compare' | 'insight') => setPanel(panel === name ? undefined : name);
  const list = { current: refs ? undefined : commit?.oid, menu, onShow: show };
  return (
    <>
      <div className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-b px-3 py-2">
        {props.bar}
        <span className="ml-auto flex items-center gap-1">
          <DiffViewMenu
            look={look}
            layout="side-by-side"
            onChange={change}
            onRefresh={history.refresh}
          />
          <IconButton
            label="Compare refs"
            icon={GitCompareArrows}
            active={panel === 'compare'}
            onClick={() => toggle('compare')}
          />
          <IconButton
            label="Insights"
            icon={ChartNoAxesColumn}
            active={panel === 'insight'}
            onClick={() => toggle('insight')}
          />
        </span>
      </div>
      {panel === 'compare' && (
        <CompareForm head={commit?.oid ?? ''} onCompare={(base, head) => setRefs({ base, head })} />
      )}
      {panel === 'insight' && (
        <div className="max-h-[45%] shrink-0 overflow-y-auto border-b p-3">
          <GitInsight {...target} />
        </div>
      )}
      <div className="flex min-h-0 flex-1">
        <ListPane label="Git history" initial={440} ownScroll>
          <div className="flex items-center gap-1 border-b p-2">
            <FilterField
              label="Search history"
              placeholder="Search message, author or path"
              value={history.typed}
              onChange={history.setTyped}
            />
          </div>
          {!history.search && (
            <div className="border-b px-2 py-1.5">
              <NativeSelect
                aria-label="Graph branch"
                size="sm"
                className="bg-background dark:bg-background"
                value={history.branch}
                onChange={(event) => history.setBranch(event.target.value)}
              >
                <NativeSelectOption value="">All branches</NativeSelectOption>
                {branches.data?.branches.map((row) => (
                  <NativeSelectOption key={row.name} value={row.name}>
                    {row.current ? `${row.name} (current)` : row.name}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            </div>
          )}
          <section data-scroller className="min-h-0 flex-1 overflow-y-auto" aria-label="Git graph">
            {history.search ? (
              <FoundCommits
                key={history.search}
                target={target}
                search={history.search}
                {...list}
              />
            ) : pages.commits.length ? (
              <CommitList pages={pages} graph {...list} />
            ) : (
              <div className="grid h-full">
                {graph.data ? (
                  <CenteredState
                    icon={GitCommitHorizontal}
                    title="No commits yet"
                    message="The first one shows here."
                  />
                ) : graph.error ? (
                  <RetryState
                    title="The history could not be read"
                    message={graph.error.message}
                    onRetry={history.refresh}
                  />
                ) : (
                  <WorkingState>Reading the commits</WorkingState>
                )}
              </div>
            )}
          </section>
        </ListPane>
        {refs ? (
          <GitComparison
            key={`${refs.base}:${refs.head}`}
            target={target}
            {...refs}
            look={look}
            onOpenFile={props.onOpenFile}
            apart
            title={
              <h3 className="font-mono text-sm font-medium [overflow-wrap:anywhere]">
                {refs.base}..{refs.head}
              </h3>
            }
          />
        ) : (
          commit && (
            <GitComparison
              key={commit.oid}
              target={target}
              base={baseOf(commit)}
              head={commit.oid}
              look={look}
              onOpenFile={props.onOpenFile}
              title={<CommitTitle commit={commit} menu={menu} />}
            />
          )
        )}
      </div>
      {actions.asked && (
        <CommitActionDialog
          asked={actions.asked}
          actions={actions}
          branch={branches.data?.branches.find((row) => row.current)?.name ?? null}
        />
      )}
    </>
  );
}
