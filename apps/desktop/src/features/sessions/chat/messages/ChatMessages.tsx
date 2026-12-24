import type { ChatItem, Config, SessionChat } from '@mesa/core';
import { Fragment, useEffect, useEffectEvent, useMemo } from 'react';
import { Muted } from '@/components/text/Muted';
import { EntryRow } from '@/features/bots/activity/EntryRow';
import { type HomeRow, homeRows, runRows } from '@/features/bots/activity/homeRows';
import { RunRow } from '@/features/bots/activity/RunRow';
import type { RunTab } from '@/features/bots/activity/useChatTabs';
import { WorkedRow } from '@/features/bots/activity/WorkedRow';
import { CommandRow } from '../commands/CommandRow';
import { commandCards } from '../commands/commandCards';
import { ReportCard } from '../crew/ReportCard';
import { WorkerStartCard } from '../crew/WorkerStartCard';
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
  /** The session takes a command card's changes: a Structured one's live chat. */
  cards: boolean;
  working: boolean;
  run?: RunTab;
  terminal?: Config['terminal'];
  onCopyCode: (code: string) => void;
  onOpenDiff?: () => void;
  onFocusComposer: () => void;
  onOlder: () => void;
}) {
  const { chat, run, working } = props;
  const messages = useMemo(() => chat?.messages ?? [], [chat]);
  const edited = turnEdits(messages);
  const cards = useMemo(
    () => (props.cards ? commandCards(messages) : { cards: new Map(), folded: new Set() }),
    [props.cards, messages],
  );
  const newestCard = [...cards.cards.keys()].at(-1);
  const activity = chat?.activity;
  const all = useMemo<HomeRow[]>(
    () =>
      activity
        ? homeRows(messages, activity, working)
        : messages.map((message) => ({ kind: 'message', message })),
    [messages, activity, working],
  );
  const rows = run ? runRows(all, run.id) : all;
  // A run from before what is read: further back, until it is there or nothing is older.
  const missing = Boolean(run && chat?.more && !rows);
  const older = useEffectEvent(props.onOlder);
  // biome-ignore lint/correctness/useExhaustiveDependencies: each longer chat looks again.
  useEffect(() => {
    if (missing) older();
  }, [missing, messages]);
  if (run && !rows && chat)
    return (
      <li>
        <Muted role="status" className="text-center">
          {missing
            ? 'Reading further back'
            : `${run.name} is not in this chat${run.note ? `: ${run.note}` : '.'}`}
        </Muted>
      </li>
    );
  const message = (item: ChatItem, inWork = false) => {
    if (cards.folded.has(item)) return null;
    const files = edited.get(item);
    return (
      <>
        {item.from === 'command' ? (
          <CommandRow
            message={item}
            sessionId={props.sessionId}
            placed={cards.cards.get(item)}
            newest={item === newestCard}
            replied={/^(agent|steps)$/.test(messages[messages.indexOf(item) + 1]?.from ?? '')}
            terminal={props.terminal}
            onFocusComposer={props.onFocusComposer}
          />
        ) : item.from !== 'steps' && item.reports ? (
          <ReportCard reports={item.reports} text={item.text} />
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
            <EditedFiles files={files} onSeeAll={props.onOpenDiff} />
          </li>
        )}
      </>
    );
  };
  return (rows ?? []).map((row, index) => {
    if (row.kind === 'entry') return <EntryRow key={row.entry.id} entry={row.entry} />;
    if (row.kind === 'run') return <RunRow key={row.run.id} run={row.run} prompt={row.prompt} />;
    if (row.kind === 'worked')
      return (
        <WorkedRow key={row.id} seconds={row.seconds}>
          {() => row.items.map((item) => <Fragment key={item.id}>{message(item, true)}</Fragment>)}
        </WorkedRow>
      );
    return (
      // Two prompts with the same words share an id: the place tells them apart.
      // biome-ignore lint/suspicious/noArrayIndexKey: messages are stateless and only prepend.
      <Fragment key={`${index}:${row.message.id}`}>{message(row.message)}</Fragment>
    );
  });
}
