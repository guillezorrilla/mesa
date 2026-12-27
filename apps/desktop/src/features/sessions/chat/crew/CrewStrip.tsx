import { Check, ChevronDown } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { type CrewCard, PHASE_STATE, type Phase, phaseWords } from '../../crew/crewPlan';
import { StateIcon } from '../../state/StateIcon';
import { useCrewChat } from './CrewChat';

/** The strip's order, by what needs the person first; finished workers go in one chip after. */
const NEED: Phase[] = ['needs-you', 'working', 'idle', 'waiting', 'ready', 'failed'];
const FINISHED: ReadonlySet<Phase> = new Set(['done', 'cancelled']);

/**
 * Above a coordinator's composer (#1350, design C): a chip per live worker with its state, asks
 * and working first, a chip opening its worker; finished workers grouped in one "N done" chip that
 * opens to theirs. Nothing when it has no workers.
 */
export function CrewStrip({ onOpen }: { onOpen?: () => void }) {
  const [folded, fold] = useState(false);
  const now = useNow();
  const crew = useCrewChat();
  const [unfolded, setUnfolded] = useState(false);
  const workers = (crew?.cards ?? []).filter((card) => card.worker);
  if (!crew || !workers.length) return null;
  const live = NEED.flatMap((phase) => workers.filter((card) => card.phase === phase));
  const done = workers.filter((card) => FINISHED.has(card.phase));
  const chip = (card: CrewCard) => {
    const words = phaseWords(card, now);
    return (
      <button
        key={card.key}
        type="button"
        data-testid="crew-chip"
        data-phase={card.phase}
        className={cn(
          'flex h-7 max-w-56 items-center gap-1.5 rounded-full border bg-card px-2.5 text-xs hover:bg-muted',
          card.phase === 'needs-you' && 'border-state-waiting',
        )}
        title={words}
        onClick={() => card.worker && crew.actions.select(card.worker.id)}
      >
        <StateIcon state={PHASE_STATE[card.phase]} className="size-3.5" />
        <span className="truncate">{card.title}</span>
        <span className="sr-only">, {words}</span>
      </button>
    );
  };
  return (
    <nav
      aria-label="Crew"
      data-testid="crew-strip"
      className="flex max-h-[22vh] flex-wrap items-center gap-1.5 overflow-y-auto rounded-xl border bg-panel p-2"
    >
      <Button size="sm" variant="ghost" aria-expanded={!folded} onClick={() => fold(!folded)}>
        <ChevronDown
          aria-hidden
          className={cn('motion-safe:transition-transform', folded && '-rotate-90')}
        />
        {live.length} active · {done.length} finished
      </Button>
      {onOpen && (
        <Button size="sm" variant="ghost" onClick={onOpen}>
          Open crew
        </Button>
      )}
      {!folded && (
        <>
          {live.map(chip)}
          {done.length > 0 && (
            <button
              type="button"
              data-testid="crew-done-chip"
              aria-expanded={unfolded}
              className="flex h-7 items-center gap-1.5 rounded-full border border-dashed px-2.5 text-muted-foreground text-xs hover:bg-muted"
              onClick={() => setUnfolded((shown) => !shown)}
            >
              <Check aria-hidden className="size-3.5 text-state-done" />
              {done.length} done
              <ChevronDown
                aria-hidden
                className={cn(
                  'size-3.5 motion-safe:transition-transform',
                  unfolded && 'rotate-180',
                )}
              />
            </button>
          )}
          {unfolded && done.map(chip)}
        </>
      )}
    </nav>
  );
}
