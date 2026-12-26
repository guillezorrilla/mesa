import { ShieldAlert } from 'lucide-react';
import { cn } from '@/lib/utils';

const Shield = ({ className }: { className?: string }) => (
  <ShieldAlert aria-hidden className={cn('shrink-0 text-state-waiting', className)} />
);

/** Beside a machine's name on a company's Mac; nothing dismisses it. */
export function RulesNote({ company }: { company: string | undefined }) {
  if (!company) return null;
  return (
    <span data-testid="rules-note" className="flex items-center gap-2 text-xs">
      <Shield className="size-4" /> {company}'s rules do not apply here
    </span>
  );
}

/** Above the button that adds one. */
export function RulesNotice({ company }: { company: string | undefined }) {
  if (!company) return null;
  return (
    <p data-testid="rules-notice" className="flex gap-2 text-sm">
      <Shield className="mt-0.5 size-4" />
      <span>
        {company}'s rules do not apply on this machine. They hold on your Mac only. Sessions on the
        machine run without its allowed agents, its locked settings, its sign-in and its activity
        record.
      </span>
    </p>
  );
}
