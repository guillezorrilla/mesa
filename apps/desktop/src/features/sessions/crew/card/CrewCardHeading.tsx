import { asleep } from '@mesa/core/browser';
import { Moon } from 'lucide-react';
import { Stat } from '@/components/figures/Stat';
import { cn } from '@/lib/utils';
import { SessionAgentIcon } from '../../state/SessionAgentIcon';
import { StateIcon } from '../../state/StateIcon';
import { stateTone } from '../../state/stateTone';
import { type CrewCard, PHASE_STATE, phaseWords } from '../crewPlan';

/**
 * A Crew card's first line: its state icon, its title (a link that opens its worker), its state
 * in words (with an asleep chip for an asleep worker) and its worker's diff counts.
 */
export function CrewCardHeading(props: {
  card: CrewCard;
  now: number;
  /** A merge went through: the state words say merged. */
  merged: boolean;
  onOpen: (id: string) => void;
}) {
  const { card } = props;
  const worker = card.worker;
  return (
    <div className="flex min-w-0 items-start gap-2.5">
      <StateIcon state={PHASE_STATE[card.phase]} className="mt-0.5 size-4" />
      <div className="grid min-w-0 flex-1 gap-0.5">
        {worker ? (
          <button
            type="button"
            className="flex min-w-0 items-center gap-1.5 text-left text-[13px] font-medium hover:underline focus-visible:outline-2 focus-visible:outline-ring"
            title={`Open ${card.title}`}
            onClick={() => props.onOpen(worker.id)}
          >
            <SessionAgentIcon agent={worker.agent} />
            <span className="truncate">{card.title}</span>
          </button>
        ) : (
          <span className="truncate text-[13px] font-medium">{card.title}</span>
        )}
        <span
          data-testid="crew-card-state"
          className={cn('text-xs', stateTone(PHASE_STATE[card.phase]).ink)}
        >
          {phaseWords(card, props.now, props.merged)}
          {worker && asleep(worker) && (
            <span
              data-testid="crew-card-asleep"
              className="ml-1.5 inline-flex items-center gap-1 rounded-full border px-1.5 text-[11px] text-muted-foreground"
            >
              <span className="sr-only">, </span>
              <Moon aria-hidden className="size-3" />
              asleep
            </span>
          )}
        </span>
      </div>
      {worker?.diff && <Stat className="text-[11px]" {...worker.diff} />}
    </div>
  );
}
