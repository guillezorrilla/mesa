import type { ApiFiltered } from '@mesa/core/browser';
import { X } from 'lucide-react';
import { useActionState, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { useCall } from '@/lib/calls/useCommand';

type Answer = { error: string } | { found: ApiFiltered };

/** Picks parts of the body with JSONPath, or XPath for XML. */
export function ResponseFilter({ body, close }: { body: string; close: () => void }) {
  const call = useCall();
  const [query, setQuery] = useState('');
  const [answer, run, pending] = useActionState(async (): Promise<Answer | undefined> => {
    if (!query.trim()) return undefined;
    const result = await call('api.filter', { query, body });
    return result.ok ? { found: result.data } : { error: result.error.message };
  }, undefined);
  const found = answer && 'found' in answer ? answer.found : undefined;
  return (
    <>
      <form action={run} className="flex shrink-0 flex-wrap items-center gap-2 pb-2">
        <Input
          autoFocus
          size="sm"
          className="max-w-96 flex-[1_1_12rem] font-mono"
          aria-label="Filter response"
          placeholder={body.trimStart().startsWith('<') ? '//item/name' : '$.items[*].id'}
          spellCheck={false}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          onKeyDown={(event) => {
            if (event.key !== 'Escape' || event.nativeEvent.isComposing) return;
            event.preventDefault();
            event.stopPropagation();
            close();
          }}
        />
        <Button type="submit" size="sm" variant="outline" disabled={pending || !query.trim()}>
          Filter
        </Button>
        <span role="status" className="text-muted-foreground text-xs tabular-nums">
          {found &&
            `${found.count} ${found.count === 1 ? 'match' : 'matches'} for ${found.kind}${found.count > found.matches.length ? `, first ${found.matches.length} shown` : ''}`}
        </span>
        <IconButton label="Close filter" icon={X} onClick={close} />
      </form>
      <ErrorLine>{answer && 'error' in answer ? answer.error : undefined}</ErrorLine>
      {found && (
        <ol className="divide-y">
          {found.matches.map((match, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: Matches of one answer do not move.
            <li key={i} className="py-1">
              <pre className="whitespace-pre-wrap font-mono text-[13px] [overflow-wrap:anywhere]">
                {match}
              </pre>
            </li>
          ))}
        </ol>
      )}
    </>
  );
}
