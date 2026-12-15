import { RefreshCw, Users, X } from 'lucide-react';
import { IconButton } from '@/components/IconButton';
import { cn } from '@/lib/utils';
import { stateTone } from '../stateTone';
import { type CrewCard, crewSummary, PHASE_STATE } from './crewPlan';

/**
 * The Crew panel's header: its cards counted by state, Refresh and Close, over a bar with one
 * segment per card in `bar`.
 */
export function CrewHeader(props: {
  cards: readonly CrewCard[];
  bar: readonly CrewCard[];
  refreshing: boolean;
  onRefresh: () => void;
  onClose: () => void;
}) {
  return (
    <header className="grid shrink-0 gap-2 border-b px-3 py-2">
      <div className="flex min-w-0 items-center gap-2">
        <Users aria-hidden className="size-4 shrink-0 text-state-working" />
        <span className="text-sm font-medium">Crew</span>
        <span data-testid="crew-summary" className="truncate text-xs text-muted-foreground">
          {crewSummary(props.cards)}
        </span>
        <span className="ml-auto" />
        <IconButton
          label="Refresh crew"
          icon={RefreshCw}
          disabled={props.refreshing}
          className={cn(props.refreshing && '[&_svg]:animate-spin')}
          onClick={props.onRefresh}
        />
        <IconButton label="Close crew" icon={X} onClick={props.onClose} />
      </div>
      {props.bar.length > 0 && (
        <div
          aria-hidden
          data-testid="crew-bar"
          className="grid gap-1"
          style={{ gridTemplateColumns: `repeat(${props.bar.length}, minmax(0, 1fr))` }}
        >
          {props.bar.map((card) => (
            <span
              key={card.key}
              data-phase={card.phase}
              className={cn('h-1.5 rounded-full', stateTone(PHASE_STATE[card.phase]).fill)}
            />
          ))}
        </div>
      )}
    </header>
  );
}
