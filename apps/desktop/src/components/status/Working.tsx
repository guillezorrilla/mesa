import type { ReactNode } from 'react';
import { Spinner } from '@/components/status/Spinner';

/** What is going on now, with a spinner; read out as it changes. */
export function Working({ children }: { children: ReactNode }) {
  return (
    <p role="status" className="flex items-center gap-2 text-muted-foreground text-sm">
      <Spinner className="size-4" />
      <span>{children}</span>
    </p>
  );
}
