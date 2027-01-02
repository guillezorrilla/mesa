import type { BotItem, Question } from '@mesa/core';
import { crewTitle } from '@mesa/core/browser';
import { Check } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { PendingPromptCard } from '@/features/sessions/answer/PendingPromptCard';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { botLabel } from '../../../botName';
import type { BotSession } from '../../../useBots';
import { needOf } from '../../item/talk/itemNeed';
import { NeedAnswer } from './NeedAnswer';
import { NeedCard, NeedTitle } from './NeedCard';

type Done = { onDone: () => Promise<unknown> };

/** An item that waits on the person, with each thing it waits for. */
export function ItemNeedCard(
  props: Done & { item: BotItem; sessions: readonly BotSession[]; onOpen: () => void },
) {
  const { item } = props;
  return (
    <NeedCard
      label={`#${item.number} ${item.title}`}
      title={
        <>
          <span className="tabular-nums">#{item.number}</span>
          <button
            type="button"
            className="truncate text-foreground hover:underline focus-visible:outline-2 focus-visible:outline-ring"
            onClick={props.onOpen}
          >
            {item.title}
          </button>
        </>
      }
      at={
        item.needs.map((need) => needOf(need).at).find(Boolean) ??
        props.sessions.find(({ id }) => id === item.workers.at(-1)?.id)?.lastState.at
      }
    >
      {item.needs.map((need) => (
        <NeedAnswer key={needOf(need).id} need={need} onDone={props.onDone} />
      ))}
      {item.needs.some(({ kind }) => kind === 'handed') && <HandedActions {...props} />}
    </NeedCard>
  );
}

/** What the person does with an item that is theirs: ends it, or says something to its bot. */
function HandedActions({ item, onDone, onOpen }: Done & { item: BotItem; onOpen: () => void }) {
  const run = useRun();
  const { act, acting } = useAct();
  const end = () =>
    void act(async () => {
      if (await run('bots.itemState', { id: item.id, state: 'succeeded' })) await onDone();
      return undefined;
    });
  return (
    <div className="flex gap-2">
      {/* A gate beside it is answered first. */}
      {item.needs.every(({ kind }) => kind !== 'gate') && (
        <Button size="sm" variant="outline" disabled={acting} onClick={end}>
          <Check aria-hidden /> Mark done
        </Button>
      )}
      <Button size="sm" variant="ghost" onClick={onOpen}>
        Reply or hand on
      </Button>
    </div>
  );
}

/** A worker's question that no item has. */
export const QuestionNeedCard = ({ question, onDone }: Done & { question: Question }) => (
  <NeedCard
    label={`${question.childName} asks`}
    title={<NeedTitle>{question.childName} asks. It belongs to no item.</NeedTitle>}
    at={question.at}
  >
    <NeedAnswer need={{ kind: 'question', question }} onDone={onDone} />
  </NeedCard>
);

/** What the session `row` of `bot` asks in its own prompt, with no item. */
export function PromptNeedCard({ row, bot }: { row: BotSession; bot: string }) {
  const who = row.home ? `${botLabel(bot)}'s chat` : crewTitle(row);
  return (
    <NeedCard
      label={`${who} asks`}
      title={
        <NeedTitle>
          {who} asks{row.home ? '' : '. It belongs to no item.'}
        </NeedTitle>
      }
      at={row.lastState.at}
    >
      <PendingPromptCard quiet session={row.id} className="mx-0 mt-0" />
    </NeedCard>
  );
}
