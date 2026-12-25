import type { PrDetail } from '@mesa/core';
import { Check, ChevronDown, ChevronRight, RotateCcw } from 'lucide-react';
import { Children, type ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import { CheckedEntry } from './CheckedEntry';
import { LineCard } from './LineCard';
import { isNewAnswer } from './newAnswer';
import { PlaceTag } from './PlaceTag';
import { SaidComment } from './SaidComment';
import { ThreadState } from './ThreadState';
import { shortPlace, type Thread } from './threadPlace';

/** A thread where it is: folded to its head, or everything that was said in it. */
export function ThreadCard(props: {
  pr: Pick<PrDetail, 'author' | 'since'>;
  thread: Thread;
  open: boolean;
  /** The one last gone to. */
  selected: boolean;
  /** It is on no line of the diff, so it says its own place. */
  placed?: boolean;
  /** The agent of the review session that ran a round. */
  checkedBy: (round: number) => string;
  onOpen: (open: boolean) => void;
  /** Resolves it or opens it again; absent where Mesa cannot (Bitbucket). */
  onResolve?: (resolved: boolean) => void;
  /** The findings and drafts that answer it, after what was said. */
  unsent?: ReactNode;
  /** At its foot, while it is open: the way to answer. */
  children?: ReactNode;
}) {
  const { pr, thread, open, onResolve } = props;
  const { verdict, resolved } = thread;
  const Chevron = open ? ChevronDown : ChevronRight;
  return (
    <LineCard
      label={`Comment by ${thread.mine ? 'You' : thread.author}, ${shortPlace(thread)}`}
      selected={props.selected}
      head={
        <>
          <button
            type="button"
            aria-expanded={open}
            className="-ml-1.5 flex min-h-8 min-w-0 flex-1 items-center gap-2 rounded-md px-1.5 text-left outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
            onClick={() => props.onOpen(!open)}
          >
            <Chevron aria-hidden className="size-4 shrink-0 text-muted-foreground" />
            <ThreadState thread={thread} />
            <PlaceTag place={thread} placed={props.placed} />
            {!open && (
              <span className="min-w-0 truncate text-muted-foreground">
                {thread.mine ? 'Your comment' : `Comment by ${thread.author}`}
              </span>
            )}
          </button>
          {onResolve && (
            <Button variant="outline" size="sm" onClick={() => onResolve(!resolved)}>
              {resolved ? (
                <RotateCcw aria-hidden />
              ) : (
                <Check aria-hidden className="text-state-idle" />
              )}
              {resolved ? 'Open again' : 'Resolve'}
            </Button>
          )}
        </>
      }
    >
      {open && (
        <>
          <ol className="grid grid-cols-[minmax(0,1fr)] gap-5">
            {thread.comments.map((comment, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: a thread only grows at its end.
              <li key={i} className="group/said">
                <SaidComment pr={pr} comment={comment} isNew={isNewAnswer(pr, thread, comment)} />
              </li>
            ))}
            {verdict && (
              <li className="group/said">
                <CheckedEntry verdict={verdict} who={props.checkedBy(verdict.round)} />
              </li>
            )}
            {Children.map(props.unsent, (each) => (
              <li className="group/said">{each}</li>
            ))}
          </ol>
          {props.children}
        </>
      )}
    </LineCard>
  );
}
