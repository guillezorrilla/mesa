import { type ReactNode, useEffect, useId, useRef } from 'react';
import { cn } from '@/lib/utils';
import { SaidText } from '../cards/SaidText';
import { type Place, shortPlace } from '../threads/threadPlace';

/** One comment in the column: who, where it is and how it starts; pressing it goes there. */
export function CommentRow(props: {
  place: Place;
  face: ReactNode;
  who: string;
  body: string;
  /** The one last gone to, kept in sight. */
  selected?: boolean;
  /** Under its text: how it stands. */
  state?: ReactNode;
  onGo: () => void;
  /** Its own buttons. */
  children?: ReactNode;
}) {
  const { place, selected } = props;
  const id = useId();
  const row = useRef<HTMLDivElement>(null);
  // Once each time it is picked, not again when the kept screen is shown again.
  const sought = useRef(false);
  useEffect(() => {
    if (selected && !sought.current) row.current?.scrollIntoView?.({ block: 'nearest' });
    sought.current = Boolean(selected);
  }, [selected]);
  return (
    <div
      ref={row}
      title={place.path ?? undefined}
      className={cn(
        'relative grid grid-cols-[1.5rem_minmax(0,1fr)] gap-x-2.5 rounded-md px-2 py-2.5 hover:bg-accent/50',
        selected && 'bg-picked hover:bg-picked',
      )}
    >
      {props.face}
      <div id={id} className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-0.5">
        <div className="flex min-w-0 items-baseline justify-between gap-2">
          <span className="min-w-0 truncate font-semibold text-[13px] first-letter:uppercase">
            {props.who}
          </span>
          <span className="max-w-3/5 shrink-0 truncate font-mono text-muted-foreground text-xs">
            {shortPlace(place)}
          </span>
        </div>
        <SaidText text={props.body} row />
        <div className="flex flex-wrap items-center gap-x-2 text-xs empty:hidden">
          {props.state}
        </div>
      </div>
      {/* Over the row and not around it, as its text has blocks of its own. */}
      <button
        type="button"
        aria-labelledby={id}
        aria-current={selected || undefined}
        className="absolute inset-0 rounded-md outline-none focus-visible:ring-[3px] focus-visible:ring-ring/80"
        onClick={props.onGo}
      />
      {props.children && (
        <div className="relative col-start-2 mt-1 flex flex-wrap gap-2 justify-self-start">
          {props.children}
        </div>
      )}
    </div>
  );
}
