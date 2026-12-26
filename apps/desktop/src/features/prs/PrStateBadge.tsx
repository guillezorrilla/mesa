import type { PrChecks } from '@mesa/core';
import { GitMerge, GitPullRequest } from 'lucide-react';
import { Badge } from '@/components/ui/badge';

type State = NonNullable<PrChecks['pr']>['state'];

const LOOK: Record<State, { label: string; tone: string }> = {
  open: { label: 'Open', tone: 'bg-state-idle/15 text-state-idle' },
  draft: { label: 'Draft', tone: 'bg-muted text-muted-foreground' },
  merged: { label: 'Merged', tone: 'bg-state-working/15 text-state-working' },
  closed: { label: 'Closed', tone: 'bg-state-failed/15 text-state-failed' },
};

/** Whether a pull request is open, a draft, merged or closed. */
export function PrStateBadge({ state }: { state: State }) {
  const { label, tone } = LOOK[state];
  const Icon = state === 'merged' ? GitMerge : GitPullRequest;
  return (
    <Badge className={tone}>
      <Icon aria-hidden />
      {label}
    </Badge>
  );
}
