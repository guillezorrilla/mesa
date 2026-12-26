import { GitBranch } from 'lucide-react';
import { cn } from '@/lib/utils';

/** A worktree's branch, its folder on hover. */
export function BranchName(props: { branch: string; path: string; className?: string }) {
  return (
    <span
      className={cn('flex items-center gap-1.5 font-mono text-[13px]', props.className)}
      title={props.path}
    >
      <GitBranch aria-hidden className="size-3.5 shrink-0" />
      <span className="truncate">{props.branch}</span>
    </span>
  );
}
