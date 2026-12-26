import { Loader2 } from 'lucide-react';
import type { ComponentProps } from 'react';
import { cn } from '@/lib/utils';

/** The one spinner: beside words that say what goes on, or named by an `aria-label`. */
export function Spinner({ className, ...props }: ComponentProps<'svg'>) {
  return (
    <Loader2
      aria-hidden={props['aria-label'] ? undefined : true}
      className={cn('shrink-0 animate-spin motion-reduce:animate-none', className)}
      {...props}
    />
  );
}
