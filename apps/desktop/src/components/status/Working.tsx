import { Loader2 } from 'lucide-react';
import type { ReactNode } from 'react';

/** What is going on now, with a spinner; read out as it changes. */
export function Working({ children }: { children: ReactNode }) {
  return (
    <p role="status" className="flex items-center gap-2 text-muted-foreground text-sm">
      <Loader2 aria-hidden className="size-4 shrink-0 animate-spin motion-reduce:animate-none" />
      <span>{children}</span>
    </p>
  );
}
