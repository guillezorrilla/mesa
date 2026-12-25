import type { PrRow } from '@mesa/core';
import { MessageSquare } from 'lucide-react';
import { UnknownFact } from '../../UnknownFact';

/** A pull request's comment threads: the open ones, and how many of mine have a new answer. */
export function CommentsFact({ threads }: Pick<PrRow, 'threads'>) {
  if (!threads) return <UnknownFact />;
  if (!threads.total) return <span className="text-muted-foreground">None</span>;
  return (
    <span className="flex flex-wrap items-center gap-x-2 gap-y-1">
      <span className="flex items-center gap-1.5">
        <MessageSquare aria-hidden className="size-3.5 shrink-0" />
        {threads.open ? `${threads.open} open` : 'All resolved'}
      </span>
      {threads.replied > 0 && (
        <span className="rounded-full bg-state-waiting/20 px-2 text-state-waiting text-xs">
          {threads.replied} new
        </span>
      )}
    </span>
  );
}
