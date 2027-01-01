import type { ChatItem } from '@mesa/core';
import { duration } from '@mesa/core/browser';
import { Working } from '@/components/status/Working';
import { useNow } from '@/lib/time/useNow';

function Elapsed({ since }: { since: number }) {
  const seconds = Math.floor((useNow(1000) - since) / 1000);
  return (
    <span aria-hidden className="font-mono text-xs tabular-nums">
      {duration(Math.max(0, seconds))}
    </span>
  );
}

/**
 * The end of a turn that goes on: an agent that thinks or waits on a call says nothing itself. It
 * counts from the turn's start, or from `workingSince` where no host says when that was.
 */
export function TurnProgress(props: { messages: readonly ChatItem[]; workingSince?: string }) {
  const started = props.messages.find((m) => m.turnStartedAt)?.turnStartedAt;
  const since = Date.parse(started ?? props.workingSince ?? '');
  return (
    <li data-testid="turn-progress">
      <Working>Working {Number.isFinite(since) && <Elapsed since={since} />}</Working>
    </li>
  );
}
