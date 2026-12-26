import type { BotProposal } from '@mesa/core';
import { GitPullRequestArrow } from 'lucide-react';
import { useState } from 'react';
import { FactList } from '@/components/lists/FactList';
import { Button } from '@/components/ui/button';
import { useChange } from '@/lib/calls/useChange';
import { useNow } from '@/lib/time/useNow';
import { botLabel } from '../../../botName';
import { WidenTick } from '../../../edit/SettingLine';
import { NeedCard } from './NeedCard';
import { leftWords, proposalTitle, proposalWords } from './proposalWords';

/** A change the bot asks for: how it is, how it would be, why, and the person's answer. */
export function ProposalCard(props: { proposal: BotProposal; onDone: () => Promise<void> }) {
  const now = useNow();
  const { proposal } = props;
  const { change, acting } = useChange(props.onDone);
  const [agreed, setAgreed] = useState(false);
  const bot = botLabel(proposal.bot);
  const { id } = proposal;
  return (
    <NeedCard
      calm
      label={`${bot} proposes: ${proposal.summary}`}
      title={
        <>
          <GitPullRequestArrow aria-hidden className="size-4 shrink-0 text-primary" />
          <span className="truncate font-medium text-foreground text-sm">
            {bot} proposes {proposalTitle(proposal)}
          </span>
        </>
      }
      aside={`expires ${leftWords(proposal.expiresAt, now)}`}
    >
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
      {proposal.stale && (
        <p role="status" className="text-muted-foreground text-xs">
          {bot} changed since it asked. Decline this one, and it can ask again.
        </p>
      )}
      {proposal.widens && !proposal.stale && (
        <div className="rounded-md bg-state-waiting/10 px-2.5 py-2">
          <WidenTick bot={bot} agreed={agreed} onAgree={setAgreed} />
        </div>
      )}
      <div className="flex gap-1.5">
        <Button
          size="xs"
          disabled={acting || proposal.stale || (proposal.widens && !agreed)}
          onClick={() => void change('bots.apply', { id, widen: proposal.widens })}
        >
          Apply
        </Button>
        <Button
          size="xs"
          variant="outline"
          disabled={acting}
          onClick={() => void change('bots.decline', { id })}
        >
          Decline
        </Button>
      </div>
    </NeedCard>
  );
}
