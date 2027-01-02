import type { BotProposal } from '@mesa/core';
import { Lightbulb } from 'lucide-react';
import { useState } from 'react';
import { FactList } from '@/components/lists/FactList';
import { Button } from '@/components/ui/button';
import { useChange } from '@/lib/calls/useChange';
import { useNow } from '@/lib/time/useNow';
import { botLabel } from '../../../botName';
import { WidenTick } from '../../../edit/SettingLine';
import { DetailsButton, NeedCard } from './NeedCard';
import { couldThen, leftWords, proposalTitle, proposalWords, titleSaysAll } from './proposalWords';

/**
 * A change the bot asks for, and the person's answer. How it is, how it would be and why open under
 * it. One whose title is not the whole change opens them first, and so does one that lets the bot do
 * more unasked, with what it could then do to agree to.
 */
export function ProposalCard(props: { proposal: BotProposal; onDone: () => Promise<void> }) {
  const now = useNow();
  const { proposal } = props;
  const { change, acting } = useChange(props.onDone);
  const [open, setOpen] = useState(false);
  const [agreed, setAgreed] = useState(false);
  const bot = botLabel(proposal.bot);
  const { id } = proposal;
  const widens = proposal.widens && !proposal.stale;
  const review = widens || (!proposal.stale && !titleSaysAll(proposal));
  const title = proposalTitle(proposal);
  return (
    <NeedCard
      mark={<Lightbulb aria-hidden />}
      label={`${bot} proposes ${title}`}
      title={<span className="min-w-0 break-words text-foreground">Proposes {title}</span>}
      aside={`expires ${leftWords(proposal.expiresAt, now)}`}
    >
      {proposal.stale && (
        <p role="status" className="text-muted-foreground text-xs">
          {bot} changed since it asked. Decline this one, and it can ask again.
        </p>
      )}
      <div className="flex flex-wrap gap-1.5">
        {review && !open ? (
          <Button size="xs" onClick={() => setOpen(true)}>
            Review
          </Button>
        ) : (
          <Button
            size="xs"
            disabled={acting || proposal.stale || (widens && !agreed)}
            onClick={() => void change('bots.apply', { id, widen: proposal.widens })}
          >
            Apply
          </Button>
        )}
        <Button
          size="xs"
          variant="outline"
          disabled={acting}
          onClick={() => void change('bots.decline', { id })}
        >
          Decline
        </Button>
        {(!review || open) && <DetailsButton open={open} onToggle={() => setOpen(!open)} />}
      </div>
      {open && (
        <>
          {widens && (
            <div className="space-y-2 rounded-md bg-state-waiting/10 px-2.5 py-2">
              <p>{couldThen(proposal)}</p>
              <WidenTick autoFocus bot={bot} agreed={agreed} onAgree={setAgreed} />
            </div>
          )}
          <FactList
            facts={[
              ['Now', proposalWords(proposal.kind, proposal.from)],
              [
                'Proposed',
                <span key="to" className="font-medium">
                  {proposalWords(proposal.kind, proposal.to)}
                </span>,
              ],
              ['Why', proposal.reason],
            ]}
          />
        </>
      )}
    </NeedCard>
  );
}
