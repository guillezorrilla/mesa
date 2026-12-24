import type { ViewQuery } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import { useCommand } from '@/lib/calls/useCommand';

/** How a tracker words the query under Advanced, and what its count takes in or leaves out. */
export type CountWords = { query: string; extra?: string };

/** How many tickets `view` lists right now, and the query Mesa sends for it under Advanced. */
export function ViewCount(props: {
  view: ViewQuery;
  name: string;
  /** What the tracker calls its items. */
  nouns: string;
  words: CountWords;
}) {
  const preview = useCommand('tickets.preview', { view: props.view });
  const data = preview.data;
  const { nouns } = props;
  const { query, extra = '' } = props.words;
  return (
    <div className="grid gap-2">
      <Muted role="status">
        {data
          ? (data.note ??
            `${data.count}${data.more ? '+' : ''} ${nouns} right now${extra}, shown as "${props.name}".`)
          : `Counting ${nouns}...`}
      </Muted>
      {data?.jql && (
        <details className="text-sm">
          <summary className="cursor-pointer text-muted-foreground">Advanced: {query}</summary>
          <pre className="mt-2 whitespace-pre-wrap break-words rounded-md bg-muted p-2.5 font-mono text-xs">
            {data.jql}
          </pre>
        </details>
      )}
    </div>
  );
}
