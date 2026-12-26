import type { StaleWorktree } from '@mesa/core';
import { daysSince } from '@mesa/core/browser';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { BranchName } from '../finished/BranchName';
import { PinButton } from '../finished/PinButton';
import { SizeText } from '../finished/SizeText';

/** One worktree the first sweep would remove: how long it has been idle, or that its pin keeps it. */
export function CleanupRow(props: { row: StaleWorktree; pinned: boolean; onPin: () => void }) {
  const now = useNow();
  const { row, pinned } = props;
  return (
    <li
      data-testid="cleanup-row"
      className={cn(
        'flex items-center gap-3 border-b px-4 py-2 last:border-b-0',
        pinned && 'bg-accent/40',
      )}
    >
      <BranchName branch={row.branch} path={row.path} className="min-w-0 flex-1" />
      <span className="text-xs text-muted-foreground">
        {pinned ? 'stays' : `${daysSince(row.lastActivity, now)}d`}
      </span>
      <SizeText
        bytes={row.sizeBytes}
        className={cn(pinned && 'text-muted-foreground line-through')}
      />
      <PinButton branch={row.branch} pinned={pinned} onClick={props.onPin} />
    </li>
  );
}
