import { counted } from '@mesa/core/browser';
import { Archive, ArrowUpDown, CircleCheck, SearchX } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ListPane } from '@/components/layout/ListPane';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryState } from '@/components/status/RetryState';
import { WorkingState } from '@/components/status/WorkingState';
import { Button } from '@/components/ui/button';
import { useBranchPr } from '@/features/prs/checks/useBranchPr';
import { useNavigate } from '@/lib/window/useNavigate';
import { GitBranches } from '../branch/GitBranches';
import { GitStashes } from '../branch/GitStashes';
import { GitSyncPanel } from '../branch/GitSyncPanel';
import { GitColumn } from '../column/GitColumn';
import { useGitColumn } from '../column/useGitColumn';
import { DiffViewMenu } from '../diff/look/DiffViewMenu';
import { DiffStack, type OpenFile } from '../diff/stack/DiffStack';
import { DiffSteps } from '../diff/stack/DiffSteps';
import { useDiffStack } from '../diff/stack/useDiffStack';
import type { useGitChanges } from './useGitChanges';

/**
 * A checkout's uncommitted changes: the staged and the other files beside one diff of them all,
 * with staging, discard, commit, stashes and the remote.
 */
export function GitUncommitted(props: {
  target: { project: string; checkout?: string };
  git: ReturnType<typeof useGitChanges>;
  /** The start of its bar. */
  bar: ReactNode;
  onOpenFile?: OpenFile;
  onHistory: (path: string) => void;
}) {
  const { target, git, onOpenFile } = props;
  const { status, changed } = git;
  const [panel, setPanel] = useState<'stashes' | 'remote'>();
  const list = useGitColumn(target, git);
  const { look, work, changes } = list;
  const navigate = useNavigate();
  const { pr, pending } = useBranchPr(target.project, list.branch.name);
  const stack = useDiffStack(list.files, `checkout:${target.project}:${target.checkout ?? ''}`, {
    ordered: true,
  });
  const { room } = stack;
  const togglePanel = (name: 'stashes' | 'remote') => setPanel(panel === name ? undefined : name);
  return (
    <div className="@container flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-b px-3 py-2">
        {props.bar}
        <span className="ml-auto flex items-center gap-1">
          <DiffSteps stack={stack} />
          <DiffViewMenu
            look={look}
            layout="side-by-side"
            onChange={list.changeLook}
            onRefresh={() => void changed()}
          />
          <IconButton
            label="Stashes"
            icon={Archive}
            active={panel === 'stashes'}
            onClick={() => togglePanel('stashes')}
          />
          <IconButton
            label="Remote"
            icon={ArrowUpDown}
            active={panel === 'remote'}
            onClick={() => togglePanel('remote')}
          />
        </span>
      </div>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: its keys walk the diff from any control inside. */}
      <div className="flex min-h-0 flex-1 @max-[650px]:flex-col" onKeyDown={stack.onKeyDown}>
        <div className="contents @max-[650px]:flex @max-[650px]:h-[48%] @max-[650px]:w-full @max-[650px]:border-b @max-[650px]:[&>section]:w-full! @max-[650px]:[&>section]:max-w-full! @max-[650px]:[&_[role=separator]]:hidden">
          <ListPane label="Git changes" ownScroll>
            <GitColumn
              target={target}
              column={list}
              current={stack.current}
              onEnter={onOpenFile}
              onOpenFile={(file, committed) =>
                committed ? props.onHistory(file.path) : stack.pick(file.key)
              }
              key={list.branch.name}
              pr={pr?.number}
              checkingPr={pending}
              onChecks={(number) =>
                navigate?.({ kind: 'pr', project: target.project, number, at: 'checks' })
              }
            />
          </ListPane>
        </div>
        <section
          ref={room}
          className="flex min-h-0 min-w-0 flex-1 flex-col bg-background"
          aria-label="Git diff"
        >
          {panel && (
            <div className="shrink-0 border-b p-3">
              {panel === 'stashes' ? (
                <GitStashes
                  key={`stashes:${target.checkout}`}
                  {...target}
                  onChanged={() => void changed()}
                />
              ) : (
                <GitSyncPanel
                  key={`sync:${target.checkout}:${git.revision}`}
                  {...target}
                  onChanged={() => void changed()}
                />
              )}
            </div>
          )}
          {stack.files.length > 0 && work.patches ? (
            <DiffStack
              stack={stack}
              look={look}
              layout="side-by-side"
              onOpenFile={onOpenFile}
              readWhole={work.readWhole}
              imageOf={work.imageOf}
              hunksOf={work.hunksOf}
            >
              {work.omitted > 0 && (
                <p className="px-3 py-3 text-xs text-state-waiting">
                  The lines of {counted(work.omitted, 'more new file')} are not shown.
                </p>
              )}
            </DiffStack>
          ) : (
            <div className="grid flex-1">
              {!status.data && status.error ? (
                <RetryState
                  title="The changes could not be read"
                  message={status.error.message}
                  onRetry={changed}
                />
              ) : !status.data ? (
                <WorkingState>Reading the changes</WorkingState>
              ) : !changes.length ? (
                <CenteredState
                  icon={CircleCheck}
                  title="Nothing to commit"
                  message="Working tree clean. Changed files show here."
                />
              ) : !stack.files.length ? (
                <CenteredState
                  icon={SearchX}
                  title="No changes match the filter"
                  message="Try a part of a file's path."
                  action={
                    <Button size="sm" variant="outline" onClick={() => list.setFilter('')}>
                      Clear the filter
                    </Button>
                  }
                />
              ) : work.error ? (
                <RetryState
                  title="The changes could not be read"
                  message={work.error.message}
                  onRetry={changed}
                />
              ) : (
                <WorkingState>Reading the changes</WorkingState>
              )}
            </div>
          )}
        </section>
      </div>
      <GitBranches branch={list.branch} />
    </div>
  );
}
