import { cn } from '@/lib/utils';

/** The priorities that stand out, in any tracker's words. */
const URGENT = /urgent|high|critical|blocker/i;

/** A ticket's priority, the pressing ones tinted; nothing when it has none. */
export function PriorityBadge({ priority }: { priority: string | null | undefined }) {
  if (!priority) return null;
  return (
    <span
      className={cn(
        'inline-block max-w-full truncate rounded-md px-2 py-0.5 text-xs first-letter:uppercase',
        URGENT.test(priority)
          ? 'bg-state-waiting/12 text-state-waiting'
          : 'bg-foreground/6 text-muted-foreground',
      )}
    >
      {priority}
    </span>
  );
}
