import type { PromptOption } from '@mesa/core';
import type { ComponentProps, ReactNode } from 'react';
import { cn } from '@/lib/utils';

/**
 * One option of a question as a tile: its `mark` (its number, or a check once picked), its label
 * and what it means, which `describedBy` names for a screen reader.
 */
export function OptionTile({
  option,
  mark,
  describedBy,
  className,
  ...button
}: Omit<ComponentProps<'button'>, 'children'> & {
  option: PromptOption;
  mark: ReactNode;
  describedBy: string;
}) {
  const means = option.description !== option.label && option.description;
  return (
    <button
      type="button"
      data-option
      aria-label={option.label}
      aria-describedby={means ? describedBy : undefined}
      className={cn(
        'flex items-start gap-3 rounded-lg border px-3 py-2 text-left outline-none transition-colors hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/80 disabled:opacity-50',
        className,
      )}
      {...button}
    >
      <span className="mt-px flex size-5 shrink-0 items-center justify-center rounded border text-muted-foreground text-xs tabular-nums">
        {mark}
      </span>
      <span className="grid gap-0.5">
        <span className="font-medium">{option.label}</span>
        {means && (
          <span id={describedBy} className="text-muted-foreground">
            {means}
          </span>
        )}
      </span>
    </button>
  );
}
