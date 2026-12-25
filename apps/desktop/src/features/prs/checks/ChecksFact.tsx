import type { PrRow } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { CircleCheck, CircleX, Clock } from 'lucide-react';
import { UnknownFact } from '../UnknownFact';

const LOOK = {
  passing: { icon: CircleCheck, tone: 'text-state-idle' },
  failing: { icon: CircleX, tone: 'text-state-failed' },
  pending: { icon: Clock, tone: 'text-muted-foreground' },
} as const;

/** How the checks of a pull request's head stand; `named`: no heading over it says they are checks. */
export function ChecksFact({ checks, named }: Pick<PrRow, 'checks'> & { named?: boolean }) {
  if (!checks) return <UnknownFact />;
  if (checks.state === 'none')
    return <span className="text-muted-foreground">{named ? 'No checks' : 'None'}</span>;
  const { icon: Icon, tone } = LOOK[checks.state];
  const words = named
    ? {
        passing: 'Checks pass',
        failing: checks.failing ? `${counted(checks.failing, 'check')} failing` : 'Checks failing',
        pending: 'Checks running',
      }
    : {
        passing: 'Pass',
        failing: checks.failing ? `${checks.failing} failing` : 'Failing',
        pending: 'Running',
      };
  return (
    <span className={`flex items-center gap-1.5 ${tone}`}>
      <Icon aria-hidden className="size-3.5 shrink-0" />
      {words[checks.state]}
    </span>
  );
}
