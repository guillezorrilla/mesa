import { crewTitle } from '@mesa/core/browser';
import { Muted } from '@/components/Muted';
import { PendingPromptCard } from '@/features/sessions/answer/PendingPromptCard';
import { botLabel } from '../../botName';
import type { BotWork } from '../useBotWork';
import { NeedAnswer, needSince } from './NeedAnswer';
import { NeedCard } from './NeedCard';

/** What of the bot waits on the person, each a card answered where it is. */
export function NeedsYou({ work }: { work: BotWork }) {
  const { waits, refresh, sessions } = work;
  if (!waits.count) return <Muted className="py-1">Nothing needs you</Muted>;
  return (
    <div className="grid gap-2">
      {waits.items.map((item) => (
        <NeedCard
          key={item.id}
          label={`#${item.number} ${item.title}`}
          title={
            <>
              <span className="font-mono">#{item.number}</span>
              <span className="truncate">{item.title}</span>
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
    </div>
  );
}
