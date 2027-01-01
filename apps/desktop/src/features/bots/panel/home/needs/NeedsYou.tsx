import { crewTitle } from '@mesa/core/browser';
import { PendingPromptCard } from '@/features/sessions/answer/PendingPromptCard';
import { useNow } from '@/lib/time/useNow';
import { useOpenItem } from '../../../activity/openItem';
import { askerOf } from '../../../advisor/AdviceSubject';
import { botLabel } from '../../../botName';
import { needOf } from '../../item/itemNeed';
import { settledProposals } from '../../openWaits';
import type { BotWork } from '../../useBotWork';
import { AdviceCard } from './AdviceCard';
import { ImprovementCard } from './ImprovementCard';
import { NeedAnswer } from './NeedAnswer';
import { NeedCard, NeedTitle } from './NeedCard';
import { ProposalCard } from './ProposalCard';
import { SettledProposal } from './SettledProposal';

/** What of the bot waits on the person, each a row answered where it is. */
export function NeedsYou({ work }: { work: BotWork }) {
  const now = useNow();
  const { waits, refresh, sessions } = work;
  const openItem = useOpenItem();
  return (
    <div className="grid gap-3">
      {waits.items.map((item) => (
        <NeedCard
          key={item.id}
          label={`#${item.number} ${item.title}`}
          title={
            <>
              <span className="tabular-nums">#{item.number}</span>
              <button
                type="button"
                className="truncate text-foreground hover:underline focus-visible:outline-2 focus-visible:outline-ring"
                onClick={() => openItem?.(item.id)}
              >
                {item.title}
              </button>
            </>
          }
          at={
            item.needs.map((need) => needOf(need).at).find(Boolean) ??
            sessions.find(({ id }) => id === item.workers.at(-1)?.id)?.lastState.at
          }
        >
          {item.needs.map((need) => (
            <NeedAnswer key={needOf(need).id} need={need} onDone={refresh} />
          ))}
        </NeedCard>
      ))}
      {waits.questions.map((question) => (
        <NeedCard
          key={question.id}
          label={`${question.childName} asks`}
          title={<NeedTitle>{question.childName} asks. It belongs to no item.</NeedTitle>}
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
            title={<NeedTitle>{who} asks. It belongs to no item.</NeedTitle>}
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
      {work.improvements && <ImprovementCard news={work.improvements} onDone={refresh} />}
      {settledProposals(work.proposals, now).map((proposal) => (
        <SettledProposal key={proposal.id} proposal={proposal} onDone={refresh} />
      ))}
    </div>
  );
}
