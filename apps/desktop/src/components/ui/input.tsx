import type * as React from 'react';
import { AS_TYPED } from '@/lib/text/asTyped';
import { cn } from '@/lib/utils';

function Input({
  className,
  type,
  size = 'default',
  ...props
}: Omit<React.ComponentProps<'input'>, 'size'> & { size?: 'sm' | 'default' }) {
  return (
    <input
      {...AS_TYPED}
      type={type}
      data-slot="input"
      data-size={size}
      className={cn(
        'h-9 w-full min-w-0 rounded-md border border-input bg-transparent px-3 py-1 text-base shadow-xs transition-[color,box-shadow] outline-none selection:bg-primary selection:text-primary-foreground file:inline-flex file:h-7 file:border-0 file:bg-transparent file:text-sm file:font-medium file:text-foreground placeholder:text-muted-foreground disabled:pointer-events-none disabled:cursor-not-allowed disabled:opacity-50 md:text-sm data-[size=sm]:h-8 data-[size=sm]:text-xs dark:bg-input/10',
        'focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/80',
        'aria-invalid:border-destructive aria-invalid:ring-destructive/20 dark:aria-invalid:ring-destructive/40',
        className,
      )}
      {...props}
    />
  );
}

export { Input };
