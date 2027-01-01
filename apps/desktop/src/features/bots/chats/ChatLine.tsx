import type { ReactNode } from 'react';
import { AgoTime } from '@/components/figures/AgoTime';
import { cn } from '@/lib/utils';

/** One of a bot's chats or runs in two lines, which opens it. */
export function ChatLine(props: {
  icon: ReactNode;
  title: string;
  said: string;
  at?: string;
  /** It is the one shown. */
  current?: boolean;
  onOpen?: () => void;
}) {
  return (
    <button
      type="button"
      disabled={!props.onOpen}
      aria-current={props.current ? 'page' : undefined}
      className={cn(
        'flex w-full min-w-0 items-center gap-3 rounded-md px-2 py-1.5 text-left hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring disabled:hover:bg-transparent',
        props.current && 'bg-picked hover:bg-picked',
      )}
      onClick={props.onOpen}
    >
      {props.icon}
      <span className="min-w-0 flex-1">
        <span className="block truncate text-sm">{props.title}</span>
        <span className="block truncate text-muted-foreground text-xs">{props.said}</span>
      </span>
      {props.at && <AgoTime at={props.at} />}
    </button>
  );
}
