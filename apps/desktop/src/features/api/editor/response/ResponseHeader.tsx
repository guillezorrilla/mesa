import { type ApiResponse, formatBytes } from '@mesa/core/browser';
import {
  Bookmark,
  BookmarkCheck,
  CircleAlert,
  CircleCheck,
  Maximize2,
  Minimize2,
  Pin,
  PinOff,
  Sparkles,
} from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Notice } from '@/components/status/Notice';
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
  openTab,
  example,
}: {
  result?: ApiResponse;
  busy: boolean;
  error?: string;
  expanded: boolean;
  expand: (value: boolean) => void;
  ask?: (kind: 'ask' | 'investigate') => void;
  exchanges?: Exchanges;
  /** Keeps this response with the request. `problem` says why it cannot. */
  example?: { saved: boolean; problem?: string; save: () => void };
  showTests: () => void;
  openTab: (tab: 'Authorization' | 'Body' | 'Settings') => void;
}) {
  const failed = result && result.status >= 400;
  const investigate = failed || error || result?.outcomes?.some((o) => !o.passed);
  const target =
    result?.status === 401 || result?.status === 403
      ? 'Authorization'
      : result?.status === 422
        ? 'Body'
        : undefined;
  const uncertain = result?.writeUnconfirmed;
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
              {!failed && result.reasonPhrase && ` ${result.reasonPhrase}`}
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
              label={exchanges.last.pinned ? 'Unpin response' : 'Pin response to compare'}
              icon={exchanges.last.pinned ? PinOff : Pin}
              disabled={!exchanges.canPin}
              onClick={() => {
                if (exchanges.last) exchanges.pin(exchanges.last);
              }}
            />
          )}
          {result && example && (
            <IconButton
              label={example.problem ?? 'Save as example'}
              icon={example.saved ? BookmarkCheck : Bookmark}
              disabled={!!example.problem}
              onClick={example.save}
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
      {failed && (
        <Notice
          className="mx-5 mt-2 shrink-0 border-state-failed/30 bg-state-failed/5 py-2"
          title={
            result.reasonPhrase ?? (result.status >= 500 ? 'Server error' : 'Request rejected')
          }
          action={
            target && (
              <Button size="sm" variant="outline" onClick={() => openTab(target)}>
                Review {target}
              </Button>
            )
          }
        >
          {uncertain && (
            <strong className="text-foreground">
              Check whether the change took effect before sending again.
            </strong>
          )}
          {result.guidance ?? errorDetail(result.status)}
        </Notice>
      )}
      {!busy &&
        exchanges?.last &&
        (exchanges.stale || exchanges.last.pinned || exchanges.entries[0] !== exchanges.last) && (
          <p className="px-5 pt-1 text-xs text-muted-foreground [overflow-wrap:anywhere]">
            {exchanges.entries[0] !== exchanges.last && 'Earlier response / '}
            {exchanges.last.pinned && 'Pinned response / '}
            {exchanges.last.environment} / {exchanges.last.method}
            {exchanges.stale && ' / Draft or settings changed'}
          </p>
        )}
    </>
  );
}

function errorDetail(status: number) {
  switch (status) {
    case 401:
      return 'Check your credentials or sign in again.';
    case 403:
      return 'Check that your account has permission for this action.';
    case 404:
      return 'Check the URL and the requested resource.';
    case 405:
      return 'Check which HTTP methods this endpoint accepts.';
    case 422:
      return 'Check the fields and values against the API requirements.';
    case 429:
      return 'Check the Retry-After header for the rate limit.';
    default:
      return status >= 500
        ? 'The server reported an error. Check the service status and logs.'
        : 'Check the response for details about what the server rejected.';
  }
}
