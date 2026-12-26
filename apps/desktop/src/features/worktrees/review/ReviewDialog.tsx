import type { WorktreeRow } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { removedText } from '../finished/totals';
import { UnreadNote } from '../finished/UnreadNote';
import { WorktreeList } from '../finished/WorktreeList';
import { LostRegistrations } from './LostRegistrations';
import { ReviewFooter } from './ReviewFooter';
import { ReviewRow, ReviewRowSkeleton, type RowPhase } from './ReviewRow';
import type { Review } from './reviewStore';
import { ScanState } from './ScanState';
import type { useReview } from './useReview';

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
        size="large"
        className="max-h-[calc(100dvh-2rem)] grid-rows-[auto_minmax(0,1fr)_auto] gap-0 p-0"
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
            <WorktreeList>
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
            </WorktreeList>
          )}
          {review.scanning && (
            <WorktreeList>
              <ReviewRowSkeleton />
              <ReviewRowSkeleton />
            </WorktreeList>
          )}
          {!busy && lost.length > 0 && (
            <LostRegistrations lost={lost} checked={review.forget} onCheck={setForget} />
          )}
          {nothing && <p className="py-6 text-center text-sm">Nothing to clean up</p>}
          {unknown > 0 && (
            <UnreadNote>
              {counted(unknown, 'worktree')} left out: {unknown === 1 ? 'its' : 'their'} changes,
              activity or pull request could not be read.
            </UnreadNote>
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
      ? `${removedText(stopped.count, stopped.freedBytes)}.`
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
