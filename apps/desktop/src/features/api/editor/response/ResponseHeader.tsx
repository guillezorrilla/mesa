import { type ApiResponse, formatBytes } from '@mesa/core/browser';
import {
  Bookmark,
  BookmarkCheck,
  CircleAlert,
  CircleCheck,
  Maximize2,
  Minimize2,
  Sparkles,
} from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { ExchangeMenu } from './ExchangeMenu';
import type { Exchanges } from './useExchanges';

export function ResponseHeader({
  result,
  busy,
  error,
  expanded,
  expand,
  exchanges,
  ask,
  showTests,
}: {
  result?: ApiResponse;
  busy: boolean;
  error?: string;
  expanded: boolean;
  expand: (value: boolean) => void;
  ask?: (kind: 'ask' | 'investigate') => void;
  exchanges?: Exchanges;
  showTests: () => void;
}) {
  const failed = result && result.status >= 400;
  const investigate = failed || error || result?.outcomes?.some((o) => !o.passed);
  const Status = failed ? CircleAlert : CircleCheck;
  return (
    <>
      <div
        className="flex flex-wrap items-center gap-x-2 gap-y-1 px-5 pt-3 text-xs text-muted-foreground tabular-nums"
        aria-live="polite"
      >
        <h3 className="mr-2 text-sm font-semibold text-foreground">Response</h3>
        {!!exchanges?.entries.length && <ExchangeMenu exchanges={exchanges} />}
        {result && (
          <>
            <span
              className={cn(
                'inline-flex items-center gap-1 rounded-md bg-current/10 px-2 py-1 font-medium',
                failed
                  ? 'text-state-failed'
                  : result.status >= 300
                    ? 'text-state-waiting'
                    : 'text-state-idle',
              )}
            >
              <Status aria-hidden className="size-3.5" /> HTTP {result.status}
            </span>
            <span>{result.elapsedMs} ms</span>
            <span>{formatBytes(result.bytes)}</span>
            {result.outcomes?.length ? (
              <button
                type="button"
                onClick={showTests}
                className={cn(
                  'underline underline-offset-4 focus-visible:ring-2',
                  result.outcomes.some((t) => !t.passed) ? 'text-state-failed' : 'text-state-idle',
                )}
              >
                {result.outcomes.filter((t) => t.passed).length}/{result.outcomes.length} tests
                passed
              </button>
            ) : null}
          </>
        )}
        <div className="ml-auto flex items-center gap-2">
          {result && exchanges?.last && (
            <IconButton
              label={exchanges.last.pinned ? 'Remove saved example' : 'Save as example'}
              icon={exchanges.last.pinned ? BookmarkCheck : Bookmark}
              disabled={!exchanges.canPin}
              onClick={() => {
                if (exchanges.last) exchanges.pin(exchanges.last);
              }}
            />
          )}

          {ask && (result || (error && !busy)) && (
            <Button
              size="sm"
              variant="outline"
              onClick={() => ask(investigate ? 'investigate' : 'ask')}
            >
              <Sparkles />
              <span className="@max-[38rem]:sr-only">
                {investigate ? 'Investigate' : 'Ask about response'}
              </span>
            </Button>
          )}
          <IconButton
            label={expanded ? 'Restore editor' : 'Expand response'}
            icon={expanded ? Minimize2 : Maximize2}
            aria-expanded={expanded}
            disabled={busy && !expanded}
            onClick={() => expand(!expanded)}
          />
        </div>
      </div>
      {!busy &&
        exchanges?.last &&
        (exchanges.stale || exchanges.last.pinned || exchanges.entries[0] !== exchanges.last) && (
          <p className="px-5 pt-1 text-xs text-muted-foreground [overflow-wrap:anywhere]">
            {exchanges.entries[0] !== exchanges.last && 'Earlier response / '}
            {exchanges.last.pinned && 'Pinned example / '}
            {exchanges.last.environment} / {exchanges.last.method}
            {exchanges.stale && ' / Draft or settings changed'}
          </p>
        )}
    </>
  );
}
