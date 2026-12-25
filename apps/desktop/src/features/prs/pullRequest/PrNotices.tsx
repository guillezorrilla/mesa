import type { PrDetail, PrSince } from '@mesa/core';
import { PR_CLIS } from '@mesa/core/browser';
import { ExternalLink as ExternalIcon } from 'lucide-react';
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
}) {
  const { pr, onAnswers } = props;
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
            <Button asChild size="xs" variant="outline" className="text-foreground">
              <a href={pr.url} target="_blank" rel="noopener noreferrer">
                {PR_CLIS[pr.provider].submit}
                <ExternalIcon aria-hidden />
              </a>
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
