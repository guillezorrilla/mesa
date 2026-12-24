import { cn } from '@/lib/utils';

/** The visual alert's dot: sessions wait for input. Its place's name says how many. */
export function WaitingDot(props: { className?: string }) {
  return (
    <span
      aria-hidden
      data-testid="sessions-waiting"
      className={cn('size-2 shrink-0 rounded-full bg-state-waiting', props.className)}
    />
  );
}
