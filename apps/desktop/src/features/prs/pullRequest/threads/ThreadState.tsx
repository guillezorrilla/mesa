import {
  Check,
  CircleCheck,
  CircleDashed,
  CircleX,
  type LucideIcon,
  MessageSquare,
} from 'lucide-react';
import { cn } from '@/lib/utils';
import type { Thread } from './threadPlace';

const STATE = {
  open: { label: 'Open', tone: '', icon: MessageSquare },
  addressed: { label: 'Addressed', tone: 'text-state-idle', icon: CircleCheck },
  partly: { label: 'Partly addressed', tone: 'text-state-waiting', icon: CircleDashed },
  not: { label: 'Not addressed', tone: 'text-state-failed', icon: CircleX },
  resolved: { label: 'Resolved', tone: 'text-state-idle', icon: Check },
} as const satisfies Record<string, { label: string; tone: string; icon: LucideIcon }>;

/**
 * How far a thread got. A review round's verdict that something is left wins over the provider's
 * resolved flag (CONTEXT.md, Comment verdict), which is then said beside it.
 */
function stateOf({ verdict, resolved }: Thread): keyof typeof STATE {
  if (resolved && (!verdict || verdict.state === 'addressed')) return 'resolved';
  return verdict?.state ?? 'open';
}

/** A thread's state, and whether its code is gone; `grouped`: its group says open or resolved. */
export function ThreadState({ thread, grouped }: { thread: Thread; grouped?: boolean }) {
  const state = stateOf(thread);
  const { label, tone, icon: Icon } = STATE[state];
  const isJudged = state !== 'open' && state !== 'resolved';
  return (
    <>
      {(isJudged || !grouped) && (
        <span className={cn('inline-flex shrink-0 items-center gap-1.5 font-medium', tone)}>
          <Icon aria-hidden className="size-[1.15em]" />
          {label}
        </span>
      )}
      {isJudged && thread.resolved && !grouped && (
        <span className="shrink-0 text-muted-foreground">Resolved</span>
      )}
      {thread.outdated && <span className="shrink-0 text-muted-foreground">Outdated</span>}
    </>
  );
}
