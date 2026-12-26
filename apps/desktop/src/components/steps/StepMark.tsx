import { Check, X } from 'lucide-react';
import { Spinner } from '@/components/status/Spinner';
import { cn } from '@/lib/utils';

/** `asks`: it waits for the person. */
export type StepState = 'todo' | 'now' | 'done' | 'failed' | 'asks';

/** The small circle before a step: its number (or a dot, so it never looks like a choice), a spinner while it runs, a check, a cross, or a mark that it waits for the person. */
export function StepMark({ state, n }: { state: StepState; n?: number }) {
  return (
    <span
      aria-hidden
      className={cn(
        'grid size-5 shrink-0 place-items-center rounded-full border text-[11px] font-medium text-muted-foreground tabular-nums',
        state === 'todo' && n === undefined && 'border-transparent',
        state === 'done' && 'border-state-idle text-state-idle',
        state === 'failed' && 'border-state-failed text-state-failed',
        state === 'asks' && 'border-state-waiting text-state-waiting',
      )}
    >
      {state === 'done' && <Check className="size-3" />}
      {state === 'failed' && <X className="size-3" />}
      {state === 'asks' && '!'}
      {state === 'now' && <Spinner className="size-3" />}
      {state === 'todo' && (n ?? <span className="size-1.5 rounded-full bg-muted-foreground/60" />)}
    </span>
  );
}
