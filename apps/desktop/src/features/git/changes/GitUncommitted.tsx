import { counted, DEFAULT_APPEARANCE } from '@mesa/core/browser';
import { ArrowUpDown, Undo2 } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ListPane } from '@/components/layout/ListPane';
import { Muted } from '@/components/text/Muted';
import { useCommand } from '@/lib/calls/useCommand';
import { GitBranches } from '../branch/GitBranches';
import { GitStashes } from '../branch/GitStashes';
import { GitSyncPanel } from '../branch/GitSyncPanel';
import { useListMode } from '../diff/fileList/useListMode';
import { DiffViewMenu } from '../diff/look/DiffViewMenu';
import { useDiffLook } from '../diff/look/useDiffLook';
import { DiffStack, type OpenFile } from '../diff/stack/DiffStack';
import { DiffSteps } from '../diff/stack/DiffSteps';
import { TreeToggle } from '../diff/stack/ListToggles';
import { useDiffStack } from '../diff/stack/useDiffStack';
import { FilterField } from './FilterField';
import { GitChangeList } from './GitChangeList';
import { GitCommitBox } from './GitCommitBox';
import { GitConflictBanner } from './GitConflictBanner';
import { type DiscardRequest, GitDiscardDialog } from './GitDiscardDialog';
import { gitSections } from './gitChanges';
import { listOrder } from './listOrder';
import type { useGitChanges } from './useGitChanges';
import { useGitWork } from './useGitWork';
import { workFiles } from './workFiles';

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
}) {
  const { target, git, onOpenFile } = props;
  const { status, acting, changed } = git;
  const [panel, setPanel] = useState<'stashes' | 'remote'>();
  const [filter, setFilter] = useState('');
  const [discarding, setDiscarding] = useState<DiscardRequest>();
  const appearance = useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE;
  const { look, change } = useDiffLook();
  const work = useGitWork(target, git, look);
  const changes = status.data?.changes ?? [];
  const conflicted = changes.filter((each) => each.conflicted).length;
  const sections = gitSections(changes, filter);
  const [tree, toggleTree] = useListMode();
  // The list and the diff show the files in one order, which is the list's.
  const files = workFiles(listOrder(sections, tree), work.patches ?? { staged: [], unstaged: [] });
  const stack = useDiffStack(files, `checkout:${target.project}:${target.checkout ?? ''}`, {
    ordered: true,
  });
  const togglePanel = (name: 'stashes' | 'remote') => setPanel(panel === name ? undefined : name);
  return (
    <>
      <div className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-b px-3 py-2">
        {props.bar}
        <span className="ml-auto flex items-center gap-1">
          <DiffSteps stack={stack} />
          <DiffViewMenu
            look={look}
            layout="side-by-side"
            onChange={change}
            onRefresh={() => void changed()}
          />
          <IconButton
            label="Remote"
            icon={ArrowUpDown}
            active={panel === 'remote'}
            onClick={() => togglePanel('remote')}
          />
        </span>
      </div>
      {status.data?.operation && conflicted > 0 && (
        <GitConflictBanner
          target={target}
          operation={status.data.operation}
          conflicted={conflicted}
        />
      )}
      {/* biome-ignore lint/a11y/noStaticElementInteractions: its keys walk the diff from any control inside. */}
      <div className="flex min-h-0 flex-1" onKeyDown={stack.onKeyDown}>
        <ListPane label="Git changes" ownScroll className="bg-card">
          <div className="flex items-center gap-1 border-b p-2">
            <FilterField
              label="Filter files"
              placeholder="Filter changes"
              value={filter}
              onChange={setFilter}
            />
            <TreeToggle tree={tree} onToggle={toggleTree} />
            <IconButton
              label="Discard all"
              icon={Undo2}
              size="icon-xs"
              disabled={acting || !changes.length}
              onClick={() => setDiscarding({ changes, all: true })}
            />
          </div>
          {!status.data && status.busy && <Muted className="p-4">Loading Git status...</Muted>}
          {status.data && !changes.length && (
            <Muted className="p-4">Nothing changed since the last commit.</Muted>
          )}
          <GitChangeList
            sections={sections}
            files={stack.files}
            tree={tree}
            current={stack.current}
            fontSize={appearance.fileTreeFontSize}
            acting={acting}
            onShow={stack.pick}
            onOpenFile={onOpenFile}
            onIndex={(action, paths) => void git.changeIndex(action, paths)}
            onDiscard={(each) => setDiscarding({ changes: [each], all: false })}
          />
          <GitCommitBox
            // A message generated for one checkout never lands in another's box.
            key={target.checkout}
            canCommit={sections.some((section) => section.title === 'Staged')}
            acting={acting}
            stashesOpen={panel === 'stashes'}
            onToggleStashes={() => togglePanel('stashes')}
            onCommit={git.commit}
            onGenerate={git.generate}
          />
        </ListPane>
        <section
          ref={stack.room}
          className="flex min-w-0 flex-1 flex-col bg-background"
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
              fontSize={appearance.diffFontSize}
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
            status.data && (
              <Muted className="grid flex-1 place-items-center">
                {!changes.length
                  ? 'Nothing to commit.'
                  : !stack.files.length
                    ? 'No changes match the filter.'
                    : work.error
                      ? `Could not read the changes: ${work.error.message}`
                      : 'Reading changes...'}
              </Muted>
            )
          )}
        </section>
      </div>
      {discarding && (
        <GitDiscardDialog
          {...target}
          request={discarding}
          onDone={async () => {
            setDiscarding(undefined);
            await changed();
          }}
          onCancel={() => setDiscarding(undefined)}
        />
      )}
      <GitBranches
        key={`branches:${target.checkout}`}
        {...target}
        onChanged={() => void changed()}
      />
    </>
  );
}
