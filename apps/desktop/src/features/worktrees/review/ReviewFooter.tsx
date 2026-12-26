import type { StaleWorktree } from '@mesa/core';
import { counted, formatBytes } from '@mesa/core/browser';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Progress } from '@/components/ui/progress';
import { totalBytes } from '../finished/totals';
import type { Review } from './reviewStore';

/**
 * Review worktrees' footer: all or none of the rows and the button that says what it removes and
 * frees; while a removal runs, how far it is. A scan and a removal go on when it closes.
 */
export function ReviewFooter(props: {
  review: Review;
  rows: readonly StaleWorktree[];
  lost: number;
  onCheckAll: (on: boolean) => void;
  /** Removes these, and forgets that many lost registrations. */
  onRemove: (rows: readonly StaleWorktree[], lost: number) => void;
  onClose: () => void;
}) {
  const { review } = props;
  const { removing, scanning } = review;
  const frame = 'flex items-center gap-2 border-t px-6 py-4';
  if (removing) {
    const gone = removing.rows.length;
    return (
      <div className={frame}>
        <div className="mr-4 flex-1 space-y-2">
          <p className="text-xs text-muted-foreground" aria-live="polite">
            Removing {Math.min(gone + 1, removing.total)} of {removing.total},{' '}
            {formatBytes(totalBytes(removing.rows))} freed so far
          </p>
          <Progress
            aria-label="Removing worktrees"
            className="h-1.5"
            value={removing.total ? (gone / removing.total) * 100 : 0}
          />
        </div>
        <Button type="button" variant="outline" onClick={props.onClose}>
          Close
        </Button>
      </div>
    );
  }
  const able = props.rows.filter((row) => !(row.path in review.failed));
  const chosen = able.filter((row) => !review.unchecked.has(row.path));
  const lost = review.forget ? props.lost : 0;
  const frees = `frees ${formatBytes(totalBytes(chosen))}`;
  const someFailed = able.length < props.rows.length;
  const nothing = able.length + props.lost === 0;
  const label =
    chosen.length > 0
      ? `Remove ${someFailed ? `the other ${chosen.length === 1 ? 'one' : chosen.length}` : counted(chosen.length, 'worktree')}, ${frees}`
      : lost > 0
        ? `Forget ${counted(lost, 'lost registration')}`
        : 'Remove';
  return (
    <div className={frame}>
      {scanning ? (
        <p className="mr-auto text-xs text-muted-foreground">
          You can close this; the scan keeps going.
        </p>
      ) : (
        able.length > 0 && (
          // biome-ignore lint/a11y/noLabelWithoutControl: the Checkbox inside is its control
          <label className="mr-auto flex items-center gap-2 text-sm">
            <Checkbox
              aria-label={`All ${able.length}`}
              checked={chosen.length === able.length}
              onCheckedChange={(on) => props.onCheckAll(on === true)}
            />
            All {able.length}
          </label>
        )
      )}
      <Button type="button" variant="outline" className="ml-auto" onClick={props.onClose}>
        {scanning || someFailed || nothing ? 'Close' : 'Cancel'}
      </Button>
      {(scanning || !nothing) && (
        <Button
          type="button"
          data-testid="review-remove"
          variant={chosen.length > 0 ? 'destructive' : 'default'}
          disabled={Boolean(scanning) || chosen.length + lost === 0}
          onClick={() => props.onRemove(chosen, lost)}
        >
          {scanning ? 'Remove' : label}
        </Button>
      )}
    </div>
  );
}
