import type { Bot } from '@mesa/core';
import { crewTitle, reportedState } from '@mesa/core/browser';
import { MessageCircle, Plus, X } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { CappedList } from '@/components/lists/CappedList';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { StateIcon } from '@/features/sessions/state/StateIcon';
import { useAct } from '@/lib/calls/useAct';
import { atWork, lastWords } from '../botActivity';
import { botLabel } from '../botName';
import { type BotSession, type Bots, chatsOf, closedChat } from '../useBots';
import { ChatLine } from './ChatLine';
import { useCloseChats } from './useCloseChat';

/** The chats the person started with `bot` for one job each, and the closed ones folded under them. */
export function SeparateChats(props: {
  bots: Bots;
  bot: Bot;
  /** The session shown now. */
  shown?: string;
  onOpen: (id: string) => void;
}) {
  const { bots, bot } = props;
  const close = useCloseChats();
  const { act, acting } = useAct();
  // The chats ticked to be closed together; none while nothing is being picked.
  const [picked, setPicked] = useState<readonly string[]>();
  const all = chatsOf(bot.name, bots.sessions);
  const open = all.filter((row) => !closedChat(row));
  const closed = all.filter(closedChat);
  const ticked = open.filter((row) => picked?.includes(row.id)).map(({ id }) => id);
  const closeTicked = () =>
    void act(async () => {
      const left = await close(ticked);
      setPicked(left.length ? left : undefined);
      return undefined;
    });
  const line = (row: BotSession) => (
    <li key={row.id} className="flex items-center gap-1">
      {picked && !closedChat(row) && (
        <Checkbox
          aria-label={`Pick ${crewTitle(row)}`}
          className="ml-2"
          disabled={acting}
          checked={picked.includes(row.id)}
          onCheckedChange={(on) =>
            setPicked(on ? [...picked, row.id] : picked.filter((each) => each !== row.id))
          }
        />
      )}
      <div className="min-w-0 flex-1">
        <ChatLine
          current={props.shown === row.id}
          icon={
            <span className="mx-0.5 flex size-4 shrink-0 items-center justify-center text-muted-foreground">
              {closedChat(row) ? (
                <MessageCircle aria-hidden className="size-4" />
              ) : (
                <StateIcon state={reportedState(row)} />
              )}
            </span>
          }
          title={crewTitle(row)}
          said={atWork(row) ? 'Working' : lastWords(row)}
          at={row.lastState.at}
          onOpen={() => props.onOpen(row.id)}
        />
      </div>
      {!picked && !closedChat(row) && (
        <IconButton
          label={`Close ${crewTitle(row)}`}
          icon={X}
          size="icon-xs"
          onClick={() => void close([row.id])}
        />
      )}
    </li>
  );
  return (
    <>
      <FoldGroup
        name="Separate chats"
        count={open.length || undefined}
        className="px-2"
        action={
          picked ? (
            <span className="flex gap-1">
              <Button
                size="xs"
                variant="ghost"
                disabled={acting}
                onClick={() => setPicked(undefined)}
              >
                Cancel
              </Button>
              <Button size="xs" disabled={acting || !ticked.length} onClick={closeTicked}>
                {`Close ${ticked.length || ''}`.trim()}
              </Button>
            </span>
          ) : (
            <span className="flex gap-1">
              {open.length > 1 && (
                <Button size="xs" variant="ghost" onClick={() => setPicked([])}>
                  Select
                </Button>
              )}
              <Button
                size="xs"
                variant="ghost"
                onClick={() => bots.openDialog({ kind: 'chat', name: bot.name })}
              >
                <Plus aria-hidden /> New chat
              </Button>
            </span>
          )
        }
      >
        {open.length ? (
          <ul className="-mx-2">{open.map(line)}</ul>
        ) : (
          <Muted size="xs">Give {botLabel(bot.name)} a job in a chat of its own.</Muted>
        )}
      </FoldGroup>
      {closed.length > 0 && (
        <FoldGroup name="Closed chats" count={closed.length} folded className="px-2">
          <CappedList items={closed} cap={12} noun="chats" className="-mx-2" render={line} />
        </FoldGroup>
      )}
    </>
  );
}
