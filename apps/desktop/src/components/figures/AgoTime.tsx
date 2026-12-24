import { shortAgo } from '@mesa/core/browser';
import { useNow } from '@/lib/time/useNow';

/** How long ago `at` was, at the end of a row: 3h, 4d. */
export function AgoTime({ at }: { at: string }) {
  const now = useNow();
  return (
    <time dateTime={at} className="shrink-0 text-muted-foreground text-xs tabular-nums">
      {shortAgo(at, now)}
    </time>
  );
}
