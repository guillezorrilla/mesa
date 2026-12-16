import type { ReactNode } from 'react';

/** What to click in Slack, one line each, with Slack's own words in <b>. */
export function SetupClicks({ children }: { children: ReactNode }) {
  return (
    <ul className="grid list-disc gap-1 pl-4 text-muted-foreground text-sm marker:text-muted-foreground/60 [&_b]:font-medium [&_b]:text-foreground">
      {children}
    </ul>
  );
}
