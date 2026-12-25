import { cn } from '@/lib/utils';
import type { Thread } from './threadPlace';

// A review round's verdict wins over the provider's resolved flag (CONTEXT.md, Comment verdict).
const STATE = {
  addressed: { label: 'Addressed', tone: 'text-state-idle' },
  partly: { label: 'Partly addressed', tone: 'text-state-waiting' },
  not: { label: 'Not addressed', tone: 'text-state-failed' },
  resolved: { label: 'Resolved', tone: 'text-state-idle' },
} as const;

/** How far a thread got, and whether its code is gone; nothing for one that is only open. */
export function ThreadState({ thread }: { thread: Thread }) {
  const state = thread.verdict?.state ?? (thread.resolved ? 'resolved' : undefined);
  return (
    <>
      {thread.outdated && <span className="shrink-0 text-muted-foreground text-xs">Outdated</span>}
      {state && (
        <span className={cn('shrink-0 text-xs', STATE[state].tone)}>{STATE[state].label}</span>
      )}
    </>
  );
}
