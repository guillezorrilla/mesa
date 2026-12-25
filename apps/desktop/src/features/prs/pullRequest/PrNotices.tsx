import type { PrDetail, PrSince } from '@mesa/core';
import { Button } from '@/components/ui/button';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { prNotices } from './notices';

/** The lines under the head: what to know of the pull request, each with the way to act on it. */
export function PrNotices(props: {
  pr: PrDetail;
  /** What the changes since my review are; none until they are read. */
  since?: PrSince | null;
  /** Goes to the first new answer to my comments; none when nobody answered. */
  onAnswers?: () => void;
  /** Goes to the first finding to decide on; none without one. */
  onDecide?: () => void;
  /** Opens Finish review. */
  onFinish: () => void;
}) {
  const { pr, onAnswers, onDecide, onFinish } = props;
  const notices = prNotices(pr, useNow(), props.since);
  if (!notices.length) return null;
  return (
    <ul data-testid="pr-status" className="shrink-0">
      {notices.map(({ kind, icon: Icon, tone, text }) => (
        <li
          key={kind}
          className={cn('flex min-h-10 items-center gap-2.5 border-b px-4 py-1 text-sm', tone)}
        >
          <Icon aria-hidden className="size-4 shrink-0" />
          <span className="min-w-0 flex-1 text-foreground">{text}</span>
          {kind === 'unsent' && (
            <Button size="xs" variant="outline" className="text-foreground" onClick={onFinish}>
              Finish review
            </Button>
          )}
          {kind === 'findings' && onDecide && (
            <Button size="xs" variant="outline" className="text-foreground" onClick={onDecide}>
              Decide
            </Button>
          )}
          {kind === 'news' && onAnswers && (
            <Button size="xs" variant="outline" className="text-foreground" onClick={onAnswers}>
              Read the answers
            </Button>
          )}
        </li>
      ))}
    </ul>
  );
}
