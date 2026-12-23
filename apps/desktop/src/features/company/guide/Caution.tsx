import { type LucideIcon, TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';

/** What an admin should know before they go on, in amber. */
export function Caution({
  icon: Icon = TriangleAlert,
  children,
}: {
  icon?: LucideIcon;
  children: ReactNode;
}) {
  return (
    <div className="flex items-start gap-3 rounded-lg border border-state-waiting/50 bg-state-waiting/10 px-4 py-3 text-sm">
      <Icon aria-hidden className="mt-0.5 size-4 shrink-0 text-state-waiting" />
      <div className="min-w-0">{children}</div>
    </div>
  );
}
