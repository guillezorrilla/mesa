import type { BotDetail } from '@mesa/core';
import { waitWords } from '@mesa/core/browser';
import { Clock, GitPullRequest } from 'lucide-react';
import { useNow } from '@/lib/time/useNow';
import { HomeRow } from './HomeRow';

/** What the bot will do once, and the time or the pull request it waits for. */
export function WaitLine(props: {
  wait: BotDetail['waits'][number];
  paused: boolean;
  onClick?: () => void;
}) {
  const now = useNow();
  const Icon = props.wait.url ? GitPullRequest : Clock;
  return (
    <HomeRow
      mark={<Icon aria-hidden className="text-muted-foreground" />}
      title={props.wait.note}
      note={waitWords(props.wait, now, props.paused)}
      onClick={props.onClick}
    />
  );
}
