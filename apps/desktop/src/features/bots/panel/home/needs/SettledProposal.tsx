import type { BotProposal } from '@mesa/core';
import { Check, Hourglass } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';

/** An answered proposal in one line: applied, to undo, or expired, to ask again. */
export function SettledProposal(props: { proposal: BotProposal; onDone: () => Promise<void> }) {
  const { id, state, summary } = props.proposal;
  const run = useRun();
  const { act, acting } = useAct();
  const applied = state === 'applied';
  const Icon = applied ? Check : Hourglass;
  const said = `${applied ? 'Applied' : 'Expired'}: ${summary}`;
  return (
    <div
      data-testid="settled-proposal"
      className={`flex items-center gap-2 rounded-lg border px-3 py-1.5 text-sm ${applied ? '' : 'border-dashed'}`}
    >
      <Icon
        aria-hidden
        className={`size-4 shrink-0 ${applied ? 'text-state-idle' : 'text-muted-foreground'}`}
      />
      <span className="min-w-0 flex-1 truncate text-muted-foreground" title={said}>
        {said}
      </span>
      <Button
        size="xs"
        variant="ghost"
        disabled={acting}
        onClick={() =>
          void act(async () => {
            await run(applied ? 'bots.undo' : 'bots.askAgain', { id });
            await props.onDone();
            return undefined;
          })
        }
      >
        {applied ? 'Undo' : 'Ask again'}
      </Button>
    </div>
  );
}
