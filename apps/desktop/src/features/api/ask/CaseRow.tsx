import type { ApiCase, ApiTestReference } from '@mesa/core/browser';
import type { ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';

/** One case of a route: which test asserts it, and what its check found on the response. */
export function CaseRow({
  status,
  name,
  test,
  skipped,
  check,
  gap,
  link,
  add,
  disabled,
}: ApiCase & {
  link: (test: ApiTestReference) => ReactNode;
  /** Unset once the question names the gap. */
  add?: () => void;
  disabled: boolean;
}) {
  return (
    <li className="flex flex-wrap items-center gap-x-3 gap-y-1 px-3 py-2">
      <div className="grid min-w-48 flex-1 gap-0.5 [overflow-wrap:anywhere]">
        <span>
          HTTP {status}, {name.toLowerCase()}
        </span>
        <span className="text-muted-foreground text-xs">
          {test ? (
            <>Matched, not run: {link(test)}</>
          ) : skipped ? (
            <>Unknown. The matching test is skipped or expected to fail: {link(skipped)}</>
          ) : (
            'Unknown. No matching assertion found.'
          )}
        </span>
        {check !== null && (
          <span className={cn('text-xs', check ? 'text-state-idle' : 'text-state-failed')}>
            Status check executed on the captured response: {check ? 'passed' : 'failed'}
          </span>
        )}
      </div>
      {gap && (
        <Button type="button" size="sm" variant="ghost" disabled={disabled || !add} onClick={add}>
          Add to question
        </Button>
      )}
    </li>
  );
}
