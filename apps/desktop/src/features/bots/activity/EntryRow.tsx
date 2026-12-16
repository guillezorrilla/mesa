import { ListTodo } from 'lucide-react';
import type { ReactNode } from 'react';
import { ExternalLink } from '@/components/ExternalLink';
import { useNavigate } from '@/lib/useNavigate';
import { type ChatEntry, entryWords, linkName, type Part } from './entryWords';
import { LinkIcon } from './LinkIcon';
import { useOpenItem } from './openItem';

const CHIP =
  'inline-flex min-w-0 max-w-80 items-center gap-1.5 rounded-md border bg-card px-2 py-0.5 text-foreground text-xs [&_svg]:size-3.5 [&_svg]:shrink-0';
const OPENS = `${CHIP} hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring`;

/** What an activity line names, opening it: a button, or the name alone where nothing opens it. */
function Chip(props: { icon?: ReactNode; children: string; onOpen?: () => void }) {
  const inside = (
    <>
      {props.icon}
      <span className="truncate">{props.children}</span>
    </>
  );
  return props.onOpen ? (
    <button type="button" className={OPENS} title={props.children} onClick={props.onOpen}>
      {inside}
    </button>
  ) : (
    <span className={CHIP}>{inside}</span>
  );
}

/** One thing that happened to an item, as a line between the messages of its bot's chat. */
export function EntryRow({ entry }: { entry: ChatEntry }) {
  const openItem = useOpenItem();
  const navigate = useNavigate();
  const { icon: Icon, ink = '', parts } = entryWords(entry);
  const { item, worker, url } = entry;
  const part = (each: Part) => {
    if (typeof each === 'string') return each;
    if (each.of === 'item')
      return (
        <Chip icon={<ListTodo aria-hidden />} onOpen={openItem && (() => openItem(item.id))}>
          {`#${item.number} ${item.title}`}
        </Chip>
      );
    if (each.of === 'worker')
      return (
        <Chip
          onOpen={worker && navigate ? () => navigate({ kind: 'session', id: worker }) : undefined}
        >
          {entry.workerName ?? worker ?? 'a worker'}
        </Chip>
      );
    return (
      url && (
        <ExternalLink href={url} className={OPENS}>
          <LinkIcon kind={entry.link} />
          <span className="truncate">{linkName(url)}</span>
        </ExternalLink>
      )
    );
  };
  return (
    <li
      data-testid="chat-activity"
      className="-my-2 flex min-w-0 flex-wrap items-center gap-2 text-[13px] text-muted-foreground"
    >
      <Icon aria-hidden className={`size-4 shrink-0 ${ink}`} />
      {parts.map((each, at) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: the words of one fixed line
        <span key={at} className="flex min-w-0">
          {part(each)}
        </span>
      ))}
    </li>
  );
}
