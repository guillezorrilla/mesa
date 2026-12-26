import { Check, type LucideIcon } from 'lucide-react';
import type { ComponentProps } from 'react';
import { cn } from '@/lib/utils';
import { Button } from '../ui/button';

/** One row of a popover's own menu: a whole-width Button with its icon and label at the start. */
export function MenuRow({ className, ...props }: ComponentProps<typeof Button>) {
  return (
    <Button
      type="button"
      variant="ghost"
      size="sm"
      className={cn('w-full justify-start gap-3 px-2 font-normal has-[>svg]:px-2', className)}
      {...props}
    />
  );
}

/** A row that is one choice of a list, checked while it is the current one. */
export function MenuChoice({
  current,
  icon: Icon,
  children,
  ...props
}: { current: boolean; icon?: LucideIcon } & ComponentProps<typeof Button>) {
  return (
    // The current one may be off, as there is nothing to change: it is not greyed for that.
    <MenuRow aria-current={current || undefined} className="disabled:opacity-100" {...props}>
      <Check aria-hidden className={current ? 'text-ring' : 'invisible'} />
      {Icon && <Icon aria-hidden className="text-muted-foreground" />}
      {children}
    </MenuRow>
  );
}
