import type { ManagedRow } from '@mesa/core';
import { sessionLabel } from '@mesa/core/browser';
import { Trash2 } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Muted } from '@/components/text/Muted';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { useDeleteBranch } from './useDeleteBranch';

/**
 * Confirms removing an ended session by listing what will be deleted: its record, hook log, and
 * output log, and, when asked, its worktree and branch, and each additional project's (listed
 * under the two choices). A worktree a newer session took over (takenOver) is not offered: it
 * stays with that session, and the dialog says so. Mesa refuses a worktree with changes before
 * anything goes; the toast says so.
 */
export function RemoveDialog(props: {
  row: ManagedRow;
  disabled: boolean;
  onRemove: (opts: { deleteWorktree: boolean; deleteBranch: boolean }) => void;
  onCancel: () => void;
}) {
  const { row } = props;
  const [deleteWorktree, setDeleteWorktree] = useState(false);
  const [deleteBranch, setDeleteBranch] = useDeleteBranch();
  const kept = new Set(row.takenOver?.map((k) => k.worktree));
  const own = row.worktree && !kept.has(row.worktree.path) ? row.worktree : undefined;
  const others = (row.additional ?? []).filter((a) => !kept.has(a.worktree.path));
  const offered = Boolean(own || others.length);
  const goes = [
    `session ${row.id}'s record, its hook log, and its output log`,
    ...(own && deleteWorktree ? [`its worktree ${own.path}`] : []),
    ...(own && deleteBranch ? [`its branch ${own.branch}`] : []),
    ...others.flatMap((a) => [
      ...(deleteWorktree ? [`${a.project}'s worktree ${a.worktree.path}`] : []),
      ...(deleteBranch ? [`${a.project}'s branch ${a.worktree.branch}`] : []),
    ]),
  ];
  return (
    <ActionDialog
      testId="remove-dialog"
      size="medium"
      title={`Remove ${sessionLabel(row)}`}
      description="This deletes, and cannot be undone:"
      submit={{
        label: (
          <>
            <Trash2 aria-hidden />
            Remove
          </>
        ),
        testId: 'remove-confirm',
        disabled: props.disabled,
        variant: 'destructive',
      }}
      // Nothing offered, nothing asked: the branch choice is remembered, not this session's.
      onSubmit={() =>
        props.onRemove({
          deleteWorktree: offered && deleteWorktree,
          deleteBranch: offered && deleteBranch,
        })
      }
      onCancel={props.onCancel}
    >
      <ul data-testid="remove-list" className="list-disc space-y-1 pl-5 text-sm">
        {goes.map((g) => (
          <li key={g}>{g}</li>
        ))}
      </ul>
      {offered && (
        <div className="grid gap-3">
          <div className="flex items-center gap-2">
            <Checkbox
              id="remove-worktree"
              data-testid="remove-worktree"
              checked={deleteWorktree}
              onCheckedChange={(v) => setDeleteWorktree(v === true)}
            />
            <Label htmlFor="remove-worktree">Also remove its worktree</Label>
          </div>
          <div className="flex items-center gap-2">
            <Checkbox
              id="remove-branch"
              data-testid="remove-branch"
              checked={deleteBranch}
              onCheckedChange={(v) => setDeleteBranch(v === true)}
            />
            <Label htmlFor="remove-branch">Also delete its branch</Label>
          </div>
          {others.length > 0 && (
            <ul className="grid gap-1 pl-6">
              {others.map((a) => (
                <li
                  key={a.project}
                  data-testid={`remove-additional-${a.project}`}
                  className="break-all text-xs text-muted-foreground"
                >
                  {a.project}: worktree {a.worktree.path}, branch {a.worktree.branch}
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
      {row.takenOver?.map((k) => (
        <Muted key={k.worktree} size="xs" data-testid="remove-kept" className="break-all">
          {k.worktree} stays, with its branch: a newer session uses it now.
        </Muted>
      ))}
    </ActionDialog>
  );
}
