import { shortAgo } from '@mesa/core/browser';

/** How long ago `at` was, at the end of a row: 3h, 4d. */
export function AgoTime({ at }: { at: string }) {
  return (
    <time dateTime={at} className="shrink-0 text-muted-foreground text-xs tabular-nums">
      {shortAgo(at, Date.now())}
    </time>
  );
}
