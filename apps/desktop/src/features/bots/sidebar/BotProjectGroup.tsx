import { ChevronDown, ChevronRight } from 'lucide-react';
import { type ReactNode, useId } from 'react';
import { CountPill } from '@/components/figures/CountPill';
import { needWords } from '../botActivity';

/** The bots of one project under its name, which folds them and then says how many need the person. */
export function BotProjectGroup(props: {
  label: string;
  folded: boolean;
  onFold: () => void;
  count: number;
  needing: number;
  children: ReactNode;
}) {
  const { folded, needing } = props;
  const id = useId();
  const Chevron = folded ? ChevronRight : ChevronDown;
  return (
    <section aria-labelledby={id} data-testid="bot-project" className="mt-1">
      <button
        type="button"
        aria-expanded={!folded}
        className="flex h-7 w-full min-w-0 items-center gap-1.5 rounded-md px-1.5 text-left text-[13px] text-muted-foreground hover:bg-accent hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
        onClick={props.onFold}
      >
        <Chevron aria-hidden className="size-3 shrink-0" />
        <span id={id} className="truncate">
          {props.label}
        </span>
        {folded && (
          <span className="ml-auto flex shrink-0 items-center gap-1.5">
            {needing > 0 && (
              <span className="text-state-waiting text-xs">{needWords(needing)}</span>
            )}
            <CountPill
              count={props.count}
              className="bg-muted font-medium text-[11px] text-muted-foreground leading-4 tabular-nums"
            />
          </span>
        )}
      </button>
      {!folded && props.children}
    </section>
  );
}
