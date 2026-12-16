import { crewTitle } from '@mesa/core/browser';
import { Muted } from '@/components/Muted';
import { PendingPromptCard } from '@/features/sessions/answer/PendingPromptCard';
import { useOpenItem } from '../../activity/openItem';
import { askerOf } from '../../advisor/AdviceSubject';
import { botLabel } from '../../botName';
import { settledProposals } from '../openWaits';
import type { BotWork } from '../useBotWork';
import { AdviceCard } from './AdviceCard';
import { NeedAnswer, needSince } from './NeedAnswer';
import { NeedCard } from './NeedCard';
import { ProposalCard } from './ProposalCard';
import { SettledProposal } from './SettledProposal';

/** What of the bot waits on the person, each a card answered where it is. */
export function NeedsYou({ work }: { work: BotWork }) {
  const { waits, refresh, sessions } = work;
  const openItem = useOpenItem();
  return (
    <div className="grid gap-2">
      {!waits.count && <Muted className="py-1">Nothing needs you</Muted>}
      {waits.items.map((item) => (
        <NeedCard
          key={item.id}
          label={`#${item.number} ${item.title}`}
          title={
            <>
              <span className="font-mono">#{item.number}</span>
              <button
                type="button"
                className="truncate hover:underline focus-visible:outline-2 focus-visible:outline-ring"
                onClick={() => openItem?.(item.id)}
              >
                {item.title}
              </button>
            </>
          }
          at={
            item.needs.map(needSince).find(Boolean) ??
            sessions.find(({ id }) => id === item.workers.at(-1)?.id)?.lastState.at
          }
        >
          {item.needs.map((need) => (
            <NeedAnswer
              key={
                need.kind === 'gate'
                  ? need.gate.id
                  : need.kind === 'question'
                    ? need.question.id
                    : need.session
              }
              need={need}
              onDone={refresh}
            />
          ))}
        </NeedCard>
      ))}
      {waits.questions.map((question) => (
        <NeedCard
          key={question.id}
          label={`${question.childName} asks`}
          title={`${question.childName} asks. It belongs to no item.`}
          at={question.at}
        >
          <NeedAnswer need={{ kind: 'question', question }} onDone={refresh} />
        </NeedCard>
      ))}
      {waits.prompts.map((row) => {
        const who = row.home ? `${botLabel(work.bot.name)}'s chat` : crewTitle(row);
        return (
          <NeedCard
            key={`${row.id}:${row.lastState.at}`}
            label={`${who} asks`}
            title={`${who} asks. It belongs to no item.`}
            at={row.lastState.at}
          >
            <PendingPromptCard quiet session={row.id} className="mx-0 mt-0" />
          </NeedCard>
        );
      })}
      {waits.advice.map((entry) => (
        <AdviceCard
          key={entry.id}
          entry={entry}
          asker={askerOf(entry, sessions)}
          onDone={refresh}
        />
      ))}
      {waits.proposals.map((proposal) => (
        <ProposalCard key={proposal.id} proposal={proposal} onDone={refresh} />
      ))}
      {settledProposals(work.proposals, Date.now()).map((proposal) => (
        <SettledProposal key={proposal.id} proposal={proposal} onDone={refresh} />
      ))}
    </div>
  );
}
