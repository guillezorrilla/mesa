import { TriangleAlert } from 'lucide-react';
import { Button } from '@/components/ui/button';
import type { CommandError } from '@/lib/calls/useCommand';
import { LAST_TURNS, shareError } from './shareWords';

/** A share over the store's cap: that it cannot be shared as it is, and a press for each way to make it smaller. */
export function ShareTooBig(props: {
  error: CommandError;
  /** How many turns are in it now. */
  turns: number | undefined;
  diff: boolean;
  onLast: (turns: number) => void;
  onNoDiff: () => void;
}) {
  const { bytes = 0, maxBytes = 0 } = (props.error.details ?? {}) as Record<string, number>;
  const { turns = 0 } = props;
  // As many turns as should fit, were they all of one size; half, when the sizes do not say.
  const fits = turns * (bytes > maxBytes ? maxBytes / bytes : 0.5);
  const fewer = LAST_TURNS.filter((n) => n < turns);
  const last = fewer.filter((n) => n <= fits).at(-1) ?? fewer[0];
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
        <div className="flex flex-wrap gap-2">
          {last && (
            <Button type="button" size="sm" variant="outline" onClick={() => props.onLast(last)}>
              Share the last {last === 1 ? 'turn' : `${last} turns`} instead
            </Button>
          )}
          {props.diff && (
            <Button type="button" size="sm" variant="outline" onClick={props.onNoDiff}>
              Leave the diff out
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
