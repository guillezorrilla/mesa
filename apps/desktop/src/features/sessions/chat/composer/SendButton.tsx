import { ArrowUp, Square } from 'lucide-react';
import type { ComponentProps } from 'react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

/** The frame of a message box. */
export const COMPOSER =
  'relative min-w-0 rounded-2xl border border-input bg-card p-2.5 shadow-sm transition-[border-color,box-shadow] focus-within:border-ring focus-within:ring-2 focus-within:ring-ring/15';

/** A message box's round button: Send, or with `stops` the Stop in its place. */
export function SendButton({
  stops,
  className,
  ...button
}: { stops?: boolean } & Omit<ComponentProps<typeof Button>, 'type' | 'size' | 'children'>) {
  return (
    <Button
      type={stops ? 'button' : 'submit'}
      size="icon-sm"
      className={cn('rounded-full bg-ring text-background hover:bg-ring/90', className)}
      {...button}
    >
      {stops ? <Square aria-hidden className="size-3 fill-current" /> : <ArrowUp aria-hidden />}
    </Button>
  );
}
