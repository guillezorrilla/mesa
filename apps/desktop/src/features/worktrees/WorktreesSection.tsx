import type { WorktreeAction, WorktreePreview, WorktreeRow } from '@mesa/core';
import { formatBytes, worktreeName } from '@mesa/core/browser';
import { FolderGit2, Plus } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { said } from '@/components/status/Toast';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useAct } from '@/lib/calls/useAct';
import type { CommandState } from '@/lib/calls/useCommand';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { cn } from '@/lib/utils';
import { CHECKOUT_COLUMNS, type Checkout, CheckoutRow } from './CheckoutRow';
import { totalBytes } from './finished/totals';
import { ReviewDialog } from './review/ReviewDialog';
import { useReview } from './review/useReview';
import {
  sortedCheckouts,
  useWorktreeSort,
  WORKTREE_SORTS,
  type WorktreeSort,
} from './useWorktreeSort';
import { WorktreeDialog } from './WorktreeDialog';

const SORT_LABELS: Record<WorktreeSort, string> = {
  name: 'Name',
  size: 'Size',
  created: 'Created',
};

/**
 * A project's Worktrees: a row per checkout whose hover actions start a session in it,
 * recycle it (reset for reuse, detached at the default branch), or remove it, each after the
 * guarded preview (CONTEXT.md, Worktree): a remove with local work lists it and asks Delete
 * anyway. Review worktrees lists the finished ones to remove together, and `cleanup` says when Mesa
 * removes them by itself. Sizes on disk load after the rows, which a menu orders by name, size or age.
 */
export function WorktreesSection(props: {
  project: string;
  exists: boolean;
  worktrees: CommandState<Checkout[]>;
  /** Opens a session running in a worktree, as clicking its row does. */
  onSession: (id: string) => void;
  /** A session in `checkout`, or in the main checkout without one. */
  onNewSession: (checkout?: string) => void;
  /** A session in a new worktree. */
  onNewWorktree: () => void;
  /** Shows the changes in a worktree. */
  onChanges: (checkout: string) => void;
  /** The control for when finished worktrees go by themselves. */
  cleanup?: ReactNode;
}) {
  const run = useRun();
  const { acting, act } = useAct();
  const [asked, setAsked] = useState<{ tree: WorktreeRow; preview: WorktreePreview }>();
  const [deleteBranch, setDeleteBranch] = useState(false);
  // The row an apply is changing, which says so until the list reloads.
  const [applying, setApplying] = useState<{ path: string; action: WorktreeAction }>();
  // Mounted once the rows have loaded: sizes come after, as du can take seconds.
  const sized = useCommand('worktrees.list', { project: props.project, sizes: true });
  const [sort, setSort] = useWorktreeSort();
  const sizes = new Map(sized.data?.map((row) => [row.path, row.sizeBytes]));
  const rows = sortedCheckouts(
    (props.worktrees.data ?? []).map((row) =>
      sizes.has(row.path) ? { ...row, sizeBytes: sizes.get(row.path) } : row,
    ),
    sort,
  );
  const total = sized.data && totalBytes(rows);
  const reload = () => Promise.all([props.worktrees.refresh(), sized.refresh()]);
  const review = useReview(props.project, reload);
  const finished = review.review.scan?.rows.length ?? 0;
  const ask = (action: WorktreeAction, tree: WorktreeRow) =>
    act(async () => {
      const preview = await run('worktrees.preview', {
        project: props.project,
        action,
        path: tree.path,
      });
      if (preview) {
        setDeleteBranch(false);
        setAsked({ tree, preview });
      }
      return undefined;
    });
  const apply = (force: boolean) =>
    act(async () => {
      if (!asked) return undefined;
      const { preview, tree } = asked;
      setAsked(undefined);
      setApplying({ path: tree.path, action: preview.action });
      const done = await run('worktrees.apply', {
        project: props.project,
        action: preview.action,
        token: preview.token,
        path: tree.path,
        force,
        deleteBranch: preview.action === 'recycle' && deleteBranch,
      });
      await reload();
      setApplying(undefined);
      if (!done) return undefined;
      const what =
        preview.action === 'recycle'
          ? `Recycled ${worktreeName(tree)} to ${done.base}${done.fetchFailed ? ' (could not fetch origin first; it may be behind)' : ''}${done.branchKept ? `; kept branch ${done.branch}: ${done.branchKept}` : ''}`
          : `Removed worktree ${worktreeName(tree)}`;
      return said(what, done);
    });
  const unpin = (tree: WorktreeRow) =>
    act(async () => {
      const done = await run('worktrees.pin', {
        project: props.project,
        path: tree.path,
        pinned: false,
      });
      await props.worktrees.refresh();
      return done && said(`Unpinned ${worktreeName(tree)}`);
    });
  return (
    <section className="space-y-3">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
        <SectionLabel className="flex items-center gap-2">
          <FolderGit2 aria-hidden className="size-4" /> Worktrees ({rows.length}
          {total === undefined ? '' : `, ${formatBytes(total)}`})
        </SectionLabel>
        {finished > 0 && <Muted size="xs">{finished} finished, ready to clean up</Muted>}
        <div className="ml-auto flex flex-wrap items-center gap-2">
          {props.cleanup}
          <div className="w-28">
            <NativeSelect
              size="sm"
              aria-label="Sort worktrees"
              value={sort}
              onChange={(event) => setSort(event.target.value as WorktreeSort)}
            >
              {WORKTREE_SORTS.map((each) => (
                <NativeSelectOption key={each} value={each}>
                  {SORT_LABELS[each]}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          </div>
          <Button size="sm" variant="outline" onClick={review.open}>
            Review worktrees
          </Button>
        </div>
      </div>
      <div className="divide-y rounded-lg border">
        <div className={cn(CHECKOUT_COLUMNS, 'h-8 text-[11px] text-muted-foreground')}>
          <span>Worktree</span>
          <span>Session or changes</span>
          <span>Created</span>
          <span>Size</span>
        </div>
        {rows.map((tree) => (
          <CheckoutRow
            key={tree.path}
            tree={tree}
            exists={props.exists}
            disabled={acting}
            applying={applying?.path === tree.path ? applying.action : undefined}
            onSession={props.onSession}
            onNewSession={() => props.onNewSession(tree.main ? undefined : tree.path)}
            onRecycle={() => ask('recycle', tree)}
            onRemove={() => ask('remove', tree)}
            onUnpin={() => unpin(tree)}
          />
        ))}
        <button
          type="button"
          className="flex h-9 w-full items-center gap-1.5 rounded-b-lg px-3 text-muted-foreground text-xs hover:bg-accent/40 hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring focus-visible:-outline-offset-2 disabled:opacity-50"
          disabled={!props.exists}
          onClick={props.onNewWorktree}
        >
          <Plus aria-hidden className="size-3.5" /> New worktree
        </button>
      </div>
      {asked && (
        <WorktreeDialog
          name={worktreeName(asked.tree)}
          preview={asked.preview}
          busy={acting}
          deleteBranch={deleteBranch}
          onDeleteBranch={setDeleteBranch}
          onConfirm={apply}
          onCancel={() => setAsked(undefined)}
        />
      )}
      {review.review.open && (
        <ReviewDialog
          project={props.project}
          review={review}
          lost={rows.filter((row) => row.state === 'stale')}
          onOpen={props.onChanges}
        />
      )}
    </section>
  );
}
