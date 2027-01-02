import { useNow } from '@/lib/time/useNow';
import { useItemOrder, useOpenItem } from '../../../activity/openItem';
import { askerOf } from '../../../advisor/AdviceSubject';
import { settledProposals } from '../../openWaits';
import type { BotWork } from '../../useBotWork';
import { AdviceCard } from './AdviceCard';
import { ImprovementCard } from './ImprovementCard';
import { ProposalCard } from './ProposalCard';
import { ItemNeedCard, PromptNeedCard, QuestionNeedCard } from './SessionNeeds';
import { SettledProposal } from './SettledProposal';

/** What of the bot waits on the person, each a row answered where it is. */
export function NeedsYou({ work }: { work: BotWork }) {
  const now = useNow();
  const { waits, refresh, sessions } = work;
  const openItem = useOpenItem();
  const order = useItemOrder();
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-3">
      {waits.items.map((item) => (
        <ItemNeedCard
          key={item.id}
          item={item}
          sessions={sessions}
          onOpen={() => openItem?.(item.id, order)}
          onDone={refresh}
        />
      ))}
      {waits.questions.map((question) => (
        <QuestionNeedCard key={question.id} question={question} onDone={refresh} />
      ))}
      {waits.prompts.map((row) => (
        <PromptNeedCard key={`${row.id}:${row.lastState.at}`} row={row} bot={work.bot.name} />
      ))}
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
