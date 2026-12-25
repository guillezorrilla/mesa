import { counted } from '@mesa/core/browser';
import { ChevronDown, ChevronRight } from 'lucide-react';
import type { ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { CommentText } from './CommentText';
import { ThreadState } from './ThreadState';
import { shortPlace, type Thread } from './threadPlace';

/** A thread where it is: folded to one line, or everything that was said in it. */
export function ThreadCard(props: {
  thread: Thread;
  open: boolean;
  /** The one last gone to. */
  selected: boolean;
  /** It is on no line of the diff, so it says its own place. */
  placed?: boolean;
  onOpen: (open: boolean) => void;
  /** Resolves it or opens it again; absent where Mesa cannot (Bitbucket). */
  onResolve?: (resolved: boolean) => void;
  /** Under what was said, while it is open: my drafts in it, and the way to answer. */
  children?: ReactNode;
}) {
  const { thread, open, onResolve } = props;
  const Chevron = open ? ChevronDown : ChevronRight;
  const who = thread.mine ? 'You' : thread.author;
  return (
    <article
      aria-label={`Comment by ${who}, ${shortPlace(thread)}`}
      aria-current={props.selected || undefined}
      className={cn(
        'my-1.5 max-w-3xl rounded-md border bg-background font-sans text-sm',
        props.selected && 'border-ring',
      )}
    >
      <header className="flex h-9 items-center gap-2 pr-1.5">
        <button
          type="button"
          aria-expanded={open}
          className="flex h-full min-w-0 flex-1 items-center gap-2 rounded-md pl-2.5 text-left outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
          onClick={() => props.onOpen(!open)}
        >
          <Chevron aria-hidden className="size-4 shrink-0 text-muted-foreground" />
          {props.placed && (
            <span className="shrink-0 font-mono text-muted-foreground text-xs">
              {shortPlace(thread)}
            </span>
          )}
          {open ? (
            <span className="truncate text-muted-foreground text-xs">
              {counted(thread.comments.length, 'comment')}
            </span>
          ) : (
            <>
              <span className="shrink-0 font-medium text-[13px]">{who}</span>
              <span className="min-w-0 truncate text-muted-foreground text-[13px]">
                {thread.body}
              </span>
            </>
          )}
        </button>
        <ThreadState thread={thread} />
        {onResolve && (
          <Button variant="ghost" size="xs" onClick={() => onResolve(!thread.resolved)}>
            {thread.resolved ? 'Reopen' : 'Resolve'}
          </Button>
        )}
      </header>
      {open && (
        <div className="grid gap-3 px-3 pt-1 pb-3">
          <ol className="grid gap-3">
            {thread.comments.map((comment, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: a thread only grows at its end.
              <li key={i}>
                <CommentText
                  comment={comment}
                  who={thread.mine && comment.author === thread.author ? 'You' : undefined}
                />
              </li>
            ))}
          </ol>
          {props.children}
        </div>
      )}
    </article>
  );
}
