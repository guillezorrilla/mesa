import type { WorktreeRow } from '@mesa/core';
import { counted, formatBytes, timeAgo, worktreeName } from '@mesa/core/browser';
import { CircleHelp, LoaderCircle, RefreshCw } from 'lucide-react';
import { IconButton } from '@/components/IconButton';
import { Muted } from '@/components/Muted';
import { Checkbox } from '@/components/ui/checkbox';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { ReviewFooter } from './ReviewFooter';
import { ReviewRow, ReviewRowSkeleton, type RowPhase } from './ReviewRow';
import type { Review } from './reviewStore';
import type { useReview } from './useReview';

const LIST = 'overflow-hidden rounded-md border bg-card';

/**
 * Review worktrees: the project's finished worktrees, all checked, with what removing them frees,
 * and the registrations whose folder is gone as one line of their own. The rows arrive while the
 * scan runs, and show the removal as it goes; one that stayed says why.
 */
export function ReviewDialog(props: {
  project: string;
  review: ReturnType<typeof useReview>;
  /** The worktrees Git still registers with no folder. */
  lost: readonly WorktreeRow[];
  /** Shows a worktree's changes. */
  onOpen: (path: string) => void;
}) {
  const { review, scan, pin, check, setForget, close, remove } = props.review;
  const { lost } = props;
  const busy = Boolean(review.scanning || review.removing);
  const rows = review.scanning?.rows ?? review.scan?.rows ?? [];
  const unknown = review.scanning ? 0 : (review.scan?.unknown ?? 0);
  const nothing = !busy && review.scan && rows.length === 0 && lost.length === 0;
  return (
    <Dialog open onOpenChange={(open) => !open && close()}>
      <DialogContent
        data-testid="review-worktrees"
        className="max-h-[calc(100dvh-2rem)] grid-rows-[auto_minmax(0,1fr)_auto] gap-0 p-0 sm:max-w-[640px]"
      >
        <DialogHeader className="px-6 pt-4 pb-4">
          <div className="flex h-5 items-center gap-2 pr-8">
            <DialogTitle>Review worktrees</DialogTitle>
            <ScanState review={review} onScan={() => void scan()} />
          </div>
          <DialogDescription>{description(props.project, review)}</DialogDescription>
        </DialogHeader>
        <div className="min-h-0 space-y-3 overflow-y-auto px-6 pb-5">
          {rows.length > 0 && (
            <ul className={LIST}>
              {rows.map((row) => (
                <ReviewRow
                  key={row.path}
                  row={row}
                  base={review.scan?.base}
                  phase={phaseOf(row.path, review)}
                  checked={!review.unchecked.has(row.path)}
                  onPin={review.scanning ? undefined : () => void pin(row)}
                  onCheck={(on) => check([row.path], on)}
                  onOpen={() => {
                    close();
                    props.onOpen(row.path);
                  }}
                />
              ))}
            </ul>
          )}
          {review.scanning && (
            <ul className={LIST}>
              <ReviewRowSkeleton />
              <ReviewRowSkeleton />
            </ul>
          )}
          {!busy && lost.length > 0 && (
            // biome-ignore lint/a11y/noLabelWithoutControl: the Checkbox inside is its control
            <label className="flex items-center gap-3 rounded-md border border-dashed px-3 py-2.5">
              <Checkbox
                aria-label={`Forget ${counted(lost.length, 'lost registration')}`}
                checked={review.forget}
                onCheckedChange={(on) => setForget(on === true)}
              />
              <span className="min-w-0 space-y-0.5">
                <span className="block text-sm">
                  Forget {counted(lost.length, 'lost registration')}
                </span>
                <span className="block text-xs text-muted-foreground [overflow-wrap:anywhere]">
                  <span className="font-mono">
                    {lost.map((tree) => tree.branch ?? worktreeName(tree)).join(', ')}
                  </span>
                  : {lost.length === 1 ? 'its folder is' : 'their folders are'} already gone. Frees
                  nothing.
                </span>
              </span>
            </label>
          )}
          {nothing && <p className="py-6 text-center text-sm">Nothing to clean up</p>}
          {unknown > 0 && (
            <Muted size="xs" className="flex items-center gap-1.5">
              <CircleHelp aria-hidden className="size-3.5 shrink-0" />
              {counted(unknown, 'worktree')} left out: {unknown === 1 ? 'its' : 'their'} changes,
              activity or pull request could not be read.
            </Muted>
          )}
        </div>
        <ReviewFooter
          review={review}
          rows={rows}
          lost={lost.length}
          onCheckAll={(on) =>
            check(
              rows.map((row) => row.path),
              on,
            )
          }
          onRemove={(chosen, forget) => void remove(chosen, forget)}
          onClose={close}
        />
      </DialogContent>
    </Dialog>
  );
}

function description(project: string, { stopped, scan }: Review) {
  if (stopped) {
    const removed = stopped.count
      ? `Removed ${counted(stopped.count, 'worktree')}, freed ${formatBytes(stopped.freedBytes)}.`
      : 'Nothing was removed.';
    return `${removed} Stopped at one that could not go; the rest were not touched.`;
  }
  return `Finished in ${project}: merged, no session, nothing uncommitted, idle for ${counted(scan?.idleDays ?? 7, 'day')}. Ignored files, such as node_modules, go with them.`;
}

function phaseOf(path: string, review: Review): RowPhase {
  const failed = review.failed[path];
  if (failed !== undefined) return { failed };
  if (!review.removing) return 'pick';
  if (review.removing.rows.some((row) => row.path === path)) return 'gone';
  return review.removing.current === path ? 'going' : 'waiting';
}

/** How far the scan is, or when it ended, with Scan again. */
function ScanState(props: { review: Review; onScan: () => void }) {
  const { scanning, removing, scannedAt } = props.review;
  if (removing) return null;
  return (
    <span className="ml-auto flex items-center gap-1 text-xs font-normal text-muted-foreground">
      {scanning ? (
        <>
          <LoaderCircle aria-hidden className="size-3.5 animate-spin" />
          {scanning.total > 0 ? `Scanning ${scanning.done} of ${scanning.total}` : 'Scanning'}
        </>
      ) : (
        <>
          {scannedAt ? `Scanned ${timeAgo(scannedAt, Date.now())}` : 'Not scanned'}
          <IconButton label="Scan again" icon={RefreshCw} size="icon-xs" onClick={props.onScan} />
        </>
      )}
    </span>
  );
}
