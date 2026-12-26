import type { PrRow } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { CircleCheck, CircleX, Clock } from 'lucide-react';
import { cn } from '@/lib/utils';
import { UnknownFact } from '../UnknownFact';

type State = NonNullable<PrRow['checks']>['state'];

const LOOK = {
  passing: { icon: CircleCheck, tone: 'text-state-idle' },
  failing: { icon: CircleX, tone: 'text-state-failed' },
  pending: { icon: Clock, tone: 'text-muted-foreground' },
} as const;

/** The state of a pull request's checks as an icon, which `label` names where no words do; none with no checks. */
export function ChecksIcon({ state, label }: { state: State; label?: string }) {
  if (state === 'none') return null;
  const { icon: Icon, tone } = LOOK[state];
  const named = label ? { role: 'img', 'aria-label': label } : { 'aria-hidden': true };
  return <Icon {...named} className={cn('size-3.5 shrink-0', tone)} />;
}

/** How they stand in words; `named`: nothing else says they are checks. */
export function checksWords({ state, failing }: NonNullable<PrRow['checks']>, named = false) {
  const words: Record<State, readonly [named: string, short: string]> = {
    none: ['No checks', 'None'],
    passing: ['Checks pass', 'Pass'],
    failing: failing
      ? [`${counted(failing, 'check')} failing`, `${failing} failing`]
      : ['Checks failing', 'Failing'],
    pending: ['Checks running', 'Running'],
  };
  return words[state][named ? 0 : 1];
}

/**
 * How the checks of a pull request's head stand; `named`: no heading over it says they are checks.
 * With `onOpen` a press shows them.
 */
export function ChecksFact(
  props: Pick<PrRow, 'checks'> & { named?: boolean; onOpen?: () => void; className?: string },
) {
  const { checks, named, onOpen } = props;
  if (!checks) return <UnknownFact />;
  const { state } = checks;
  const look = cn(
    'flex items-center gap-1.5',
    state === 'none' ? 'text-muted-foreground' : LOOK[state].tone,
    props.className,
  );
  const says = (
    <>
      <ChecksIcon state={state} />
      {checksWords(checks, named)}
    </>
  );
  if (!onOpen) return <span className={look}>{says}</span>;
  return (
    <button
      type="button"
      title="Show the checks"
      className={cn(
        look,
        'rounded-sm outline-none hover:underline focus-visible:ring-[3px] focus-visible:ring-ring/80',
      )}
      onClick={onOpen}
    >
      {says}
    </button>
  );
}
