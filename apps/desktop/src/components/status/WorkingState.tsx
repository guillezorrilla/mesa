import type { ReactNode } from 'react';
import { Working } from './Working';

/** A read that has nothing to show yet, in the middle of the space of what it will show. */
export function WorkingState({ children }: { children: ReactNode }) {
  return (
    <div className="flex min-h-full flex-1 items-center justify-center p-6">
      <Working>{children}</Working>
    </div>
  );
}
