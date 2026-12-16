import { shortAgo } from '@mesa/core/browser';
import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';

/** One card of Needs you: what it is about and how old, then the question and its answers. */
export function NeedCard(props: {
  /** Its accessible name. */
  label: string;
  title: ReactNode;
  at?: string;
  /** In place of its age. */
  aside?: string;
  /** A proposal is asked for later, not now: it has no amber. */
  calm?: boolean;
  children: ReactNode;
}) {
  return (
    <article
      aria-label={props.label}
      data-testid="need-card"
      className={cn(
        'grid gap-2.5 rounded-lg border p-3 text-sm',
        !props.calm && 'border-state-waiting bg-state-waiting/10',
      )}
    >
      <header className="flex min-w-0 items-baseline gap-2 text-muted-foreground text-xs">
        <span className="flex min-w-0 flex-1 items-center gap-1.5">{props.title}</span>
        {props.aside && <span className="shrink-0">{props.aside}</span>}
        {props.at && (
          <time dateTime={props.at} className="shrink-0 tabular-nums">
            {shortAgo(props.at, Date.now())}
          </time>
        )}
      </header>
      {props.children}
    </article>
  );
}
