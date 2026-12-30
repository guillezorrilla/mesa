import type { ReactNode } from 'react';

/** What a draft says on request, folded under one line. */
export function DraftDetails({ summary, children }: { summary: ReactNode; children: ReactNode }) {
  return (
    <details className="min-w-0">
      <summary className="cursor-pointer rounded-sm focus-visible:ring-2 focus-visible:ring-ring">
        {summary}
      </summary>
      <div className="grid gap-1 py-1">{children}</div>
    </details>
  );
}
