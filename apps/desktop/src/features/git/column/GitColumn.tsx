import { DEFAULT_APPEARANCE } from '@mesa/core/browser';
import { GitCompareArrows, Undo2 } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { CenteredState } from '@/components/status/CenteredState';
import { Kbd } from '@/components/text/Kbd';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { PrForm } from '@/features/prs/create/PrForm';
import { useCommand } from '@/lib/calls/useCommand';
import { FilterField } from '../changes/FilterField';
import { GitChangeList } from '../changes/GitChangeList';
import { GitConflictBanner } from '../changes/GitConflictBanner';
import { type DiscardRequest, GitDiscardDialog } from '../changes/GitDiscardDialog';
import type { DiffFile } from '../diff/diffFiles';
import { TreeToggle } from '../diff/stack/ListToggles';
import { BranchBar } from './BranchBar';
import { CommitForm } from './CommitForm';
import { CommittedFiles } from './CommittedFiles';
import { useGitColumn } from './useGitColumn';

/**
 * A checkout's Git in a slim column: its branch with Create PR, the commit, and its changes, staged
 * and not. With nothing to commit it lists what its commits changed.
 */
export function GitColumn(props: {
  target: { project: string; checkout?: string };
  /** Its open pull request's number. */
  pr?: number;
  /** The file open beside it. */
  shown?: string;
  onOpenFile: (file: DiffFile) => void;
  /** Shows the whole diff, with its keys. */
  all?: { shortcut: string; show: () => void };
  /** Shows the pull request's checks. */
  onChecks: () => void;
}) {
  const { target, onOpenFile, all } = props;
  const column = useGitColumn(target);
  const { git, changes, files, branch } = column;
  const status = git.status.data;
  const [form, setForm] = useState(false);
  const [discarding, setDiscarding] = useState<DiscardRequest>();
  const appearance = useCommand('config.get').data?.appearance ?? DEFAULT_APPEARANCE;
  if (!status)
    return <CenteredState message={git.status.error?.message ?? 'Reading the changes...'} />;
  const conflicted = changes.filter((each) => each.conflicted).length;
  const open = (key: string) => {
    const file = files.find((each) => each.key === key);
    if (file) onOpenFile(file);
  };
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      <BranchBar
        project={target.project}
        branch={branch}
        changed={changes.length}
        pr={props.pr}
        creating={form}
        onChecks={props.onChecks}
        onCreate={() => setForm(true)}
      />
      {status.operation && conflicted > 0 && (
        <GitConflictBanner target={target} operation={status.operation} conflicted={conflicted} />
      )}
      {form && branch.name ? (
        <PrForm
          {...target}
          branch={branch.name}
          uncommitted={changes.length}
          onClose={() => setForm(false)}
          onMade={() => {
            setForm(false);
            props.onChecks();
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
            current={files.find((file) => file.path === props.shown)}
            fontSize={appearance.fileTreeFontSize}
            acting={git.acting}
            onShow={open}
            onOpenFile={onOpenFile}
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
          onOpenFile={onOpenFile}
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
