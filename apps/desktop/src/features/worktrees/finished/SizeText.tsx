import { formatBytes } from '@mesa/core/browser';
import { cn } from '@/lib/utils';

/** What removing a worktree frees, as its row's last column. */
export function SizeText(props: { bytes: number | null; className?: string }) {
  return (
    <span className={cn('w-18 shrink-0 text-right text-sm tabular-nums', props.className)}>
      {props.bytes === null ? 'unknown' : formatBytes(props.bytes)}
    </span>
  );
}
