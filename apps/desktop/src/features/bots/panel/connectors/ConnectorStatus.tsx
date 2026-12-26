import { CircleCheck, TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';

/** What is wrong with a connector, in a few words. */
export function Warned({ children }: { children: ReactNode }) {
  return (
    <span className="flex items-center gap-1 text-state-waiting text-xs">
      <TriangleAlert aria-hidden className="size-3.5 shrink-0" /> {children}
    </span>
  );
}

export function Connected() {
  return (
    <span className="flex items-center gap-1 text-state-idle text-xs">
      <CircleCheck aria-hidden className="size-3.5" /> Connected
    </span>
  );
}
