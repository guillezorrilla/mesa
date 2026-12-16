import type { BotProposal } from '@mesa/core';
import { GitPullRequestArrow } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/useAct';
import { useRun } from '@/lib/useCommand';
import { botLabel } from '../../botName';
import { WidenTick } from '../../edit/SettingLine';
import { NeedCard } from './NeedCard';
import { leftWords, proposalWords } from './proposalWords';

/** A change the bot asks for: how it is, how it would be, why, and the person's answer. */
export function ProposalCard(props: { proposal: BotProposal; onDone: () => Promise<void> }) {
  const { proposal } = props;
  const run = useRun();
  const { act, acting } = useAct();
  const [agreed, setAgreed] = useState(false);
  const bot = botLabel(proposal.bot);
  const answer = (how: 'apply' | 'decline') =>
    void act(async () => {
      const { id } = proposal;
      const done = await (how === 'apply'
        ? run('bots.apply', { id, widen: proposal.widens })
        : run('bots.decline', { id }));
      await props.onDone();
      return done && 'warning' in done && done.warning
        ? { text: String(done.warning), tone: 'alert' }
        : undefined;
    });
  const sides = [
    ['Now', proposalWords(proposal.kind, proposal.from)],
    ['Proposed', proposalWords(proposal.kind, proposal.to)],
    ['Why', proposal.reason],
  ];
  return (
    <NeedCard
      calm
      label={`${bot} proposes: ${proposal.summary}`}
      title={
        <>
          <GitPullRequestArrow aria-hidden className="size-4 shrink-0 text-primary" />
          <span className="truncate font-medium text-foreground text-sm">
            {bot} proposes a change
          </span>
        </>
      }
      aside={`expires ${leftWords(proposal.expiresAt, Date.now())}`}
    >
      <dl className="grid grid-cols-[4.5rem_minmax(0,1fr)] gap-x-2 gap-y-1">
        {sides.map(([name, value]) => (
          <div key={name} className="contents">
            <dt className="text-muted-foreground">{name}</dt>
            <dd
              className={`whitespace-pre-wrap break-words ${name === 'Proposed' ? 'font-medium' : ''}`}
            >
              {value}
            </dd>
          </div>
        ))}
      </dl>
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
          onClick={() => answer('apply')}
        >
          Apply
        </Button>
        <Button size="xs" variant="outline" disabled={acting} onClick={() => answer('decline')}>
          Decline
        </Button>
      </div>
    </NeedCard>
  );
}
