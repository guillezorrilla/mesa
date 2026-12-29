import { GitCompareArrows, Undo2 } from 'lucide-react';
import { useState } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { IconButton } from '@/components/controls/IconButton';
import { RetryState } from '@/components/status/RetryState';
import { WorkingState } from '@/components/status/WorkingState';
import { Kbd } from '@/components/text/Kbd';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { PrForm } from '@/features/prs/create/PrForm';
import { GitChangeList } from '../changes/GitChangeList';
import { GitConflictBanner } from '../changes/GitConflictBanner';
import { type DiscardRequest, GitDiscardDialog } from '../changes/GitDiscardDialog';
import type { DiffFile } from '../diff/diffFiles';
import type { OpenFile } from '../diff/stack/DiffStack';
import { TreeToggle } from '../diff/stack/ListToggles';
import { BranchBar } from './BranchBar';
import { CommitForm } from './CommitForm';
import { CommittedFiles } from './CommittedFiles';
import type { GitColumnState } from './useGitColumn';

/**
 * A checkout's Git in a slim column: its branch with Create PR, the commit, and its changes, staged
 * and not. With nothing to commit it lists what its commits changed.
 */
export function GitColumn(props: {
  target: { project: string; checkout?: string };
  /** Its open pull request's number. */
  pr?: number;
  checkingPr?: boolean;
  /** The file open beside it. */
  shown?: string;
  column: GitColumnState;
  current?: DiffFile;
  onEnter?: OpenFile;
  /** `committed` when its changes are in the branch's commits, not in the checkout. */
  onOpenFile: (file: DiffFile, committed: boolean) => void;
  /** Shows the whole diff, with its keys. */
  all?: { shortcut: string; show: () => void };
  /** Shows the pull request's checks. */
  onChecks: (number: number) => void;
}) {
  const { target, onOpenFile, all } = props;
  const { column } = props;
  const { git, changes, files, branch } = column;
  const status = git.status.data;
  const [form, setForm] = useState(false);
  const [discarding, setDiscarding] = useState<DiscardRequest>();
  if (!status)
    return git.status.error ? (
      <RetryState
        title="The changes could not be read"
        message={git.status.error.message}
        onRetry={git.changed}
      />
    ) : (
      <WorkingState>Reading the changes</WorkingState>
    );
  const open = (key: string) => {
    const file = files.find((each) => each.key === key);
    if (file) onOpenFile(file, false);
  };
  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-y-auto [&>:not(section)]:shrink-0">
      <BranchBar
        project={target.project}
        branch={branch}
        changed={changes.length}
        pr={props.pr}
        creating={form || Boolean(props.checkingPr)}
        onChecks={props.onChecks}
        onCreate={() => setForm(true)}
      />
      <GitConflictBanner target={target} status={status} />
      {form && branch.name ? (
        <PrForm
          key={branch.name}
          {...target}
          branch={branch.name}
          existing={props.pr}
          uncommitted={changes.length}
          onClose={() => setForm(false)}
          onMade={(number) => {
            setForm(false);
            props.onChecks(number);
          }}
        />
      ) : (
        <CommitForm key={target.checkout} column={column} target={target} />
      )}
      {all && (
        <div className="px-3 pb-3">
          <Button size="sm" variant="outline" onClick={all.show}>
            <GitCompareArrows aria-hidden /> View all changes
            <Kbd shortcut={all.shortcut} />
          </Button>
        </div>
      )}
      {changes.length > 0 ? (
        <>
          <div className="flex items-center gap-1 px-3 pb-2">
            <FilterField
              label="Filter files"
              placeholder="Filter changes"
              value={column.filter}
              onChange={column.setFilter}
            />
            <TreeToggle tree={column.tree} onToggle={column.toggleTree} />
            <IconButton
              label="Discard all"
              icon={Undo2}
              size="icon-xs"
              disabled={git.acting}
              onClick={() => setDiscarding({ changes, all: true })}
            />
          </div>
          {!files.length && <Muted className="px-3 text-xs">No changes match the filter.</Muted>}
          <GitChangeList
            sections={column.sections}
            files={files}
            tree={column.tree}
            current={props.current ?? files.find((file) => file.path === props.shown)}
            acting={git.acting}
            onShow={open}
            onOpenFile={props.onEnter ?? ((file) => onOpenFile(file, false))}
            onIndex={(action, paths) => void git.changeIndex(action, paths)}
            onDiscard={(each) => setDiscarding({ changes: [each], all: false })}
          />
        </>
      ) : (
        <CommittedFiles
          revision={git.revision}
          target={target}
          branch={branch}
          tree={column.tree}
          onOpenFile={(file) => onOpenFile(file, true)}
        />
      )}
      {discarding && (
        <GitDiscardDialog
          {...target}
          request={discarding}
          onDone={async () => {
            setDiscarding(undefined);
            await git.changed();
          }}
          onCancel={() => setDiscarding(undefined)}
        />
      )}
    </div>
  );
}
