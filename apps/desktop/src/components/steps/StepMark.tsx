import { Check, Loader2, X } from 'lucide-react';
import type { StartStep } from '@/lib/calls/runSteps';
import { cn } from '@/lib/utils';

/** `asks`: it waits for the person. */
export type StepState = StartStep['state'] | 'asks';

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
      {state === 'now' && <Loader2 className="size-3 animate-spin motion-reduce:animate-none" />}
      {state === 'todo' && (n ?? <span className="size-1.5 rounded-full bg-muted-foreground/60" />)}
    </span>
  );
}
