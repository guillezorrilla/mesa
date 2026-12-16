import type { ReactNode } from 'react';

/** What to click in Slack, in order, one line each, with Slack's own words in <b>. */
export function SetupClicks({ children }: { children: ReactNode }) {
  return (
    <ol className="grid list-decimal gap-1.5 pl-5 text-muted-foreground text-sm marker:tabular-nums [&_b]:font-medium [&_b]:text-foreground">
      {children}
    </ol>
  );
}
