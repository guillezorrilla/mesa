import { cn } from '@/lib/utils';

/** How far along a short guide is: a bar for each step, and its number in words. */
export function StepBar({ at, of }: { at: number; of: number }) {
  return (
    <div className="flex flex-1 items-center gap-2">
      <span aria-hidden className="flex flex-1 gap-1">
        {Array.from({ length: of }, (_, index) => (
          <span
            // biome-ignore lint/suspicious/noArrayIndexKey: the bars are alike and never move.
            key={index}
            className={cn('h-1 w-5 rounded-full', index < at ? 'bg-primary' : 'bg-border')}
          />
        ))}
      </span>
      <span className="text-muted-foreground text-xs tabular-nums">
        Step {at} of {of}
      </span>
    </div>
  );
}
