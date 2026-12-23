import type { ComponentProps } from 'react';
import { cn } from '@/lib/utils';

/** What went wrong, read out as it appears; nothing while nothing did. */
export function ErrorLine({ className, children, ...props }: ComponentProps<'p'>) {
  if (!children) return null;
  return (
    <p role="alert" className={cn('text-destructive text-sm', className)} {...props}>
      {children}
    </p>
  );
}
