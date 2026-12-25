import type { PrRow } from '@mesa/core';
import { Badge } from '@/components/ui/badge';
import { cn } from '@/lib/utils';

const LOOK = {
  Draft: 'text-muted-foreground',
  Conflicts: 'border-state-failed/60 text-state-failed',
  Merged: 'border-state-idle/60 text-state-idle',
  Closed: 'text-muted-foreground',
} as const;
const BADGES = Object.keys(LOOK) as (keyof typeof LOOK)[];

/** What stands out of a pull request's state: Draft and Conflicts while open, else how it ended. */
export function PrBadges({ pr }: { pr: PrRow }) {
  const open = pr.turn !== 'done';
  const shown = {
    Draft: open && pr.draft,
    Conflicts: open && pr.conflict,
    Merged: pr.reason === 'merged',
    Closed: pr.reason === 'closed',
  };
  return BADGES.filter((badge) => shown[badge]).map((badge) => (
    <Badge key={badge} variant="outline" className={cn('rounded-md px-1.5 py-0', LOOK[badge])}>
      {badge}
    </Badge>
  ));
}
