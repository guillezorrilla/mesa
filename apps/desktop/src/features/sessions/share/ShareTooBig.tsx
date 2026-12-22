import { TriangleAlert } from 'lucide-react';
import { Button } from '@/components/ui/button';
import type { CommandError } from '@/lib/useCommand';
import { LAST_TURNS, shareError } from './shareWords';

/** A share over the store's cap: that it cannot be shared as it is, and one press that makes it smaller. */
export function ShareTooBig(props: {
  error: CommandError;
  /** How many turns are in it now. */
  turns: number | undefined;
  diff: boolean;
  onLast: (turns: number) => void;
  onNoDiff: () => void;
}) {
  const { bytes = 1, maxBytes = 0 } = (props.error.details ?? {}) as Record<string, number>;
  // As many turns as should fit, were they all of one size.
  const fits = (props.turns ?? 0) * Math.min(1, maxBytes / bytes);
  const last = LAST_TURNS.filter((n) => n < (props.turns ?? 0) && n <= fits).at(-1);
  return (
    <div
      role="alert"
      data-testid="share-too-big"
      className="flex gap-3 rounded-lg border border-state-waiting/40 bg-state-waiting/10 p-3"
    >
      <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-state-waiting" />
      <div className="grid justify-items-start gap-2 text-sm">
        <p className="font-medium">This session is too big to share</p>
        <p className="text-muted-foreground">{shareError(props.error)}</p>
        {last ? (
          <Button type="button" size="sm" variant="outline" onClick={() => props.onLast(last)}>
            Share the last {last === 1 ? 'turn' : `${last} turns`} instead
          </Button>
        ) : (
          props.diff && (
            <Button type="button" size="sm" variant="outline" onClick={props.onNoDiff}>
              Leave the diff out
            </Button>
          )
        )}
      </div>
    </div>
  );
}
