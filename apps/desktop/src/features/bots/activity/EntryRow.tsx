import { linkName, type Part } from '@mesa/core/browser';
import { List } from 'lucide-react';
import type { ReactNode } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { AgentMark } from '@/components/figures/AgentMark';
import { useNavigate } from '@/lib/window/useNavigate';
import { BotAvatar } from '../avatar/BotAvatar';
import { botLabel } from '../botName';
import { useBotsContext } from '../useBots';
import { type ChatEntry, entryWords, itemStateMark } from './entryWords';
import { LinkIcon } from './LinkIcon';
import { useOpenItem } from './openItem';

const CHIP =
  'inline-flex min-w-0 max-w-80 items-center gap-1.5 rounded-lg bg-muted px-2 py-0.5 text-foreground text-sm [&_svg]:size-3.5 [&_svg]:shrink-0';
const OPENS = `${CHIP} hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring`;

/** What an activity line names, opening it: a button, or the name alone where nothing opens it. */
function Chip(props: {
  icon?: ReactNode;
  /** In full, when the words leave something out. */
  title?: string;
  children: string;
  onOpen?: () => void;
}) {
  const inside = (
    <>
      {props.icon}
      <span className="truncate">{props.children}</span>
    </>
  );
  return props.onOpen ? (
    <button
      type="button"
      className={OPENS}
      title={props.title ?? props.children}
      onClick={props.onOpen}
    >
      {inside}
    </button>
  ) : (
    <span className={CHIP}>{inside}</span>
  );
}

/**
 * One thing that happened to an item, as a line between the messages of its bot's chat, or of its
 * group's, where `who` did it has its picture there. `said`: with what was said with it under it.
 */
export function EntryRow(props: { entry: ChatEntry & { who?: string }; said?: boolean }) {
  const { entry } = props;
  const openItem = useOpenItem();
  const navigate = useNavigate();
  const bots = useBotsContext();
  const sessions = bots?.sessions;
  const who = bots?.named(entry.who);
  const { icon: Icon, ink = '', parts, said } = entryWords(entry);
  const { item, worker, url } = entry;
  const agent = sessions?.find(({ id }) => id === worker)?.agent;
  const failed = entry.kind === 'finished' && entry.outcome === 'failed';
  const ofWorker = entry.kind === 'started' || entry.kind === 'finished';
  const state = itemStateMark(entry);
  const part = (each: Part) => {
    if (typeof each === 'string') return each;
    if (each.of === 'item')
      return (
        <Chip
          icon={state && <state.icon aria-hidden className={state.ink} />}
          title={`#${item.number} ${item.title}`}
          onOpen={openItem && (() => openItem(item.id))}
        >
          {item.title}
        </Chip>
      );
    if (each.of === 'worker') {
      const name = entry.workerName ?? worker ?? 'a worker';
      if (!worker || !navigate) return <span className="truncate text-foreground">{name}</span>;
      return (
        <button
          type="button"
          className="truncate rounded text-foreground hover:underline focus-visible:outline-2 focus-visible:outline-ring"
          onClick={() => navigate({ kind: 'session', id: worker })}
        >
          {name}
        </button>
      );
    }
    return (
      url && (
        <ExternalLink href={url} className={OPENS}>
          <LinkIcon kind={entry.link} />
          <span className="truncate">{linkName(url)}</span>
        </ExternalLink>
      )
    );
  };
  const mark =
    ofWorker && agent && !failed ? (
      <AgentMark agent={agent} className="size-4" />
    ) : ofWorker ? (
      <Icon aria-hidden className={`size-4 shrink-0 ${ink}`} />
    ) : (
      !who && <List aria-hidden className="size-4 shrink-0" />
    );
  const words = parts.map((each, at) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: the words of one fixed line
    <span key={at} className="flex min-w-0">
      {part(each)}
    </span>
  ));
  if (!props.said)
    return (
      <li
        data-testid="chat-activity"
        className="-my-2 flex min-w-0 flex-wrap items-center gap-2 text-[15px] text-muted-foreground"
      >
        {mark}
        {words}
      </li>
    );
  return (
    <li data-testid="chat-activity" className="flex min-w-0 gap-3 text-muted-foreground text-sm">
      <span className="flex h-6 w-6 shrink-0 items-center justify-center">
        {who ? (
          <span title={botLabel(who.name)} className="flex">
            <BotAvatar avatar={who.avatar} size={16} />
            <span className="sr-only">{botLabel(who.name)}:</span>
          </span>
        ) : (
          mark
        )}
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex min-h-6 min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
          {who && mark}
          {words}
        </div>
        {said && <p className="mt-1 line-clamp-2 whitespace-pre-wrap break-words">{said}</p>}
      </div>
    </li>
  );
}
