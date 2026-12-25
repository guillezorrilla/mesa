import { type ReactNode, useEffect, useRef } from 'react';
import { cn } from '@/lib/utils';
import { type Place, shortPlace } from '../threads/threadPlace';

/** One comment in the column: where it is and how it starts; pressing it goes there. */
export function CommentRow(props: {
  place: Place;
  /** Who said it, when its group does not. */
  who?: string;
  body: string;
  /** The one last gone to, kept in sight. */
  selected?: boolean;
  /** At the end of its first line: how it stands. */
  state?: ReactNode;
  /** Under its text. */
  note?: ReactNode;
  /** None when there is nowhere to go, as for a review's summary. */
  onGo?: () => void;
}) {
  const { place, selected } = props;
  const row = useRef<HTMLButtonElement>(null);
  // Once each time it is picked, not again when the kept screen is shown again.
  const sought = useRef(false);
  useEffect(() => {
    if (selected && !sought.current) row.current?.scrollIntoView?.({ block: 'nearest' });
    sought.current = Boolean(selected);
  }, [selected]);
  return (
    <button
      ref={row}
      type="button"
      aria-current={selected || undefined}
      disabled={!props.onGo}
      title={place.path ?? undefined}
      className={cn(
        'grid w-full gap-1 rounded-md px-2.5 py-2 text-left outline-none enabled:hover:bg-accent/50 focus-visible:ring-[3px] focus-visible:ring-ring/50',
        selected && 'bg-accent',
      )}
      onClick={props.onGo}
    >
      <span className="flex min-w-0 items-center gap-2">
        <span className="min-w-0 flex-1 truncate font-mono text-muted-foreground text-xs">
          {shortPlace(place)}
        </span>
        {props.state}
      </span>
      <span className="line-clamp-3 break-words text-[13px] leading-snug">
        {props.who && <span className="font-medium">{props.who} </span>}
        {props.body}
      </span>
      {props.note && <span className="text-muted-foreground text-xs">{props.note}</span>}
    </button>
  );
}
