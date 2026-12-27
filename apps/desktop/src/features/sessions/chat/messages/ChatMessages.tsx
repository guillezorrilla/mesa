import type { ChatItem, Config, SessionChat } from '@mesa/core';
import { Fragment, useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { EntryRow } from '@/features/bots/activity/EntryRow';
import type { HomeRow } from '@/features/bots/activity/homeRows';
import { RunRow } from '@/features/bots/activity/RunRow';
import type { RunTab } from '@/features/bots/activity/useChatTabs';
import { WorkedRow } from '@/features/bots/activity/WorkedRow';
import { CommandRow } from '../commands/CommandRow';
import { ReportCard } from '../crew/ReportCard';
import { WorkerStartCard } from '../crew/WorkerStartCard';
import { rowId, type useRows } from '../navigation/history';
import { RowChoices } from '../reading/reading';
import type { useChatScroll } from '../useChatScroll';
import { ChatRow } from './ChatRow';
import { EditedFiles } from './EditedFiles';
import { turnEdits } from './turnEdits';

/**
 * A chat's messages as its list's rows: a slash command with its output, a turn's changed files
 * after it, a worker's card where it started. A bot's Home chat has its activity between them, and
 * `run` leaves only that run of it.
 */
export function ChatMessages(props: {
  sessionId: string;
  chat: SessionChat | undefined;
  transcript: ReturnType<typeof useRows>;
  scroll: ReturnType<typeof useChatScroll>;
  divider?: HomeRow;
  reveal?: HomeRow;
  run?: RunTab;
  terminal?: Config['terminal'];
  onCopyCode: (code: string) => void;
  onOpenDiff?: () => void;
  onFocusComposer: () => void;
}) {
  const {
    chat,
    run,
    transcript: { rows, cards, missing },
    scroll,
  } = props;
  const [choices] = useState(() => new Map<string, unknown>());
  const messages = chat?.messages ?? [];
  const edited = turnEdits(messages);
  const newestCard = cards && [...cards.keys()].at(-1);
  const message = (item: ChatItem, inWork = false) => {
    const files = edited.get(item);
    return (
      <>
        {item.from === 'command' ? (
          <CommandRow
            key={String(item === newestCard)}
            message={item}
            sessionId={props.sessionId}
            placed={cards?.get(item)}
            newest={item === newestCard}
            replied={/^(agent|steps)$/.test(messages[messages.indexOf(item) + 1]?.from ?? '')}
            terminal={props.terminal}
            onFocusComposer={props.onFocusComposer}
          />
        ) : item.from !== 'steps' && item.reports ? (
          <ReportCard id={item.id} reports={item.reports} text={item.text} />
        ) : (
          <ChatRow message={item} onCopyCode={props.onCopyCode} />
        )}
        {item.from === 'steps' &&
          !inWork &&
          item.steps.map(
            (step) =>
              step.workers && (
                <WorkerStartCard key={step.id} workers={step.workers} command={step.line} />
              ),
          )}
        {files && (
          <li>
            <EditedFiles turn={item.turnId ?? item.id} files={files} onSeeAll={props.onOpenDiff} />
          </li>
        )}
      </>
    );
  };
  const draw = (row: HomeRow) => {
    if (row.kind === 'entry') return <EntryRow key={row.entry.id} entry={row.entry} />;
    if (row.kind === 'run') return <RunRow key={row.run.id} run={row.run} prompt={row.prompt} />;
    if (row.kind === 'worked')
      return (
        <WorkedRow reveal={props.reveal === row} id={row.id} key={row.id} seconds={row.seconds}>
          {() => row.items.map((item) => <Fragment key={item.id}>{message(item, true)}</Fragment>)}
        </WorkedRow>
      );
    return <Fragment key={row.message.id}>{message(row.message)}</Fragment>;
  };
  return (
    <RowChoices value={choices}>
      <div className="flow-root" ref={scroll.list} style={{ paddingBottom: scroll.tail }}>
        {missing && run && chat && (
          <Muted role="status" className="text-center">
            {chat.more
              ? 'Reading further back'
              : `${run.name} is not in this chat${run.note ? `: ${run.note}` : '.'}`}
          </Muted>
        )}
        {scroll.visible.map(({ index, gap }) => {
          const row = rows[index];
          if (!row) return null;
          const id = rowId(row);
          return (
            <ol
              key={id}
              data-chat-row={id}
              style={{ marginTop: gap }}
              className="flex min-w-0 flex-col gap-2 pb-5"
            >
              {row === props.divider && (
                <li className="flex items-center gap-3 text-xs text-muted-foreground before:h-px before:flex-1 before:bg-border after:h-px after:flex-1 after:bg-border">
                  Where you left off
                </li>
              )}
              {draw(row)}
            </ol>
          );
        })}
      </div>
    </RowChoices>
  );
}
