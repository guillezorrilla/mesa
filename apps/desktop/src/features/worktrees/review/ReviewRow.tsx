import type { StaleWorktree } from '@mesa/core';
import { counted, formatBytes, timeAgo } from '@mesa/core/browser';
import {
  Check,
  GitBranch,
  GitMerge,
  GitPullRequest,
  LoaderCircle,
  Pin,
  TriangleAlert,
} from 'lucide-react';
import type { ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { cn } from '@/lib/utils';

const DAY_MS = 86_400_000;

/** `34 days ago`: a finished worktree is idle for days, which a date would hide. */
export function daysAgo(at: string, now: number) {
  const days = Math.floor((now - Date.parse(at)) / DAY_MS);
  return days < 1 ? timeAgo(at, now) : `${counted(days, 'day')} ago`;
}

/** Where the row is: to pick, waiting for its turn, going, gone, or why it stayed. */
export type RowPhase = 'pick' | 'waiting' | 'going' | 'gone' | { failed: string };

/** One finished worktree: its branch, why it is finished and since when, and what it frees. */
export function ReviewRow(props: {
  row: StaleWorktree;
  base?: string;
  phase: RowPhase;
  checked: boolean;
  /** Pin and keep, once the scan has ended. */
  onPin?: () => void;
  onCheck: (on: boolean) => void;
  /** Shows what changed in one that stayed. */
  onOpen: () => void;
}) {
  const { row, phase } = props;
  const failed = typeof phase === 'object' ? phase.failed : undefined;
  const Why = row.reason === 'merged' ? GitMerge : GitPullRequest;
  return (
    <li
      data-testid="review-row"
      data-phase={failed === undefined ? phase : 'failed'}
      className={cn(
        'flex items-center gap-3 border-b px-4 py-2.5 last:border-b-0',
        phase === 'gone' && 'opacity-60',
        failed !== undefined && 'bg-destructive/5',
      )}
    >
      <span className="flex size-4 shrink-0 items-center justify-center">
        {phase === 'gone' ? (
          <Check aria-hidden className="size-4 text-state-idle" />
        ) : phase === 'going' ? (
          <LoaderCircle aria-hidden className="size-4 animate-spin text-muted-foreground" />
        ) : failed !== undefined ? (
          <TriangleAlert aria-hidden className="size-4 text-destructive" />
        ) : (
          <Checkbox
            aria-label={`Remove ${row.branch}`}
            checked={props.checked}
            disabled={phase === 'waiting'}
            onCheckedChange={(on) => props.onCheck(on === true)}
          />
        )}
      </span>
      <div className="min-w-0 flex-1 space-y-0.5">
        <p className="flex items-center gap-1.5 font-mono text-[13px]" title={row.path}>
          <GitBranch aria-hidden className="size-3.5 shrink-0" />
          <span className="truncate">{row.branch}</span>
        </p>
        {phase === 'gone' ? (
          <Detail>Removed with its branch</Detail>
        ) : phase === 'going' ? (
          <Detail>Removing...</Detail>
        ) : failed !== undefined ? (
          <p className="text-xs text-destructive [overflow-wrap:anywhere]">Not removed: {failed}</p>
        ) : (
          <Detail>
            <Why aria-hidden className="size-3.5 shrink-0 text-state-idle" />
            {row.reason === 'merged'
              ? `Merged into ${props.base ?? 'main'}`
              : 'Pull request merged'}
            , last active {daysAgo(row.lastActivity, Date.now())}
          </Detail>
        )}
      </div>
      {failed !== undefined ? (
        <Button type="button" variant="outline" size="xs" onClick={props.onOpen}>
          Open worktree
        </Button>
      ) : (
        phase === 'pick' &&
        props.onPin && (
          <Button
            type="button"
            variant="outline"
            size="xs"
            aria-label={`Pin and keep ${row.branch}`}
            onClick={props.onPin}
          >
            <Pin aria-hidden /> Pin and keep
          </Button>
        )
      )}
      <span
        className={cn(
          'w-18 shrink-0 text-right text-sm tabular-nums',
          phase === 'gone' && 'line-through',
        )}
      >
        {row.sizeBytes === null ? 'unknown' : formatBytes(row.sizeBytes)}
      </span>
    </li>
  );
}

function Detail(props: { children: ReactNode }) {
  return (
    <p className="flex items-center gap-1.5 text-xs text-muted-foreground">{props.children}</p>
  );
}

/** A row still being looked for. */
export function ReviewRowSkeleton() {
  return (
    <li aria-hidden className="flex items-center gap-3 border-b px-4 py-3 last:border-b-0">
      <span className="size-4 animate-pulse rounded bg-muted" />
      <span className="flex-1 space-y-1.5">
        <span className="block h-3 w-2/5 animate-pulse rounded bg-muted" />
        <span className="block h-2 w-3/5 animate-pulse rounded bg-muted/70" />
      </span>
      <span className="h-3 w-14 animate-pulse rounded bg-muted/70" />
    </li>
  );
}
