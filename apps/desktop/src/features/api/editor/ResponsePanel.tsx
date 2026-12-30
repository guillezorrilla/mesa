import { type ApiResponse, formatBytes } from '@mesa/core/browser';
import {
  Bookmark,
  BookmarkCheck,
  CircleAlert,
  CircleCheck,
  Copy,
  Download,
  Maximize2,
  Minimize2,
  SendHorizontal,
  Sparkles,
} from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { TabLine } from '@/components/controls/TabLine';
import { CenteredState } from '@/components/status/CenteredState';
import { ErrorLine } from '@/components/status/ErrorLine';
import { WorkingState } from '@/components/status/WorkingState';
import { Button } from '@/components/ui/button';
import { useCopyText } from '@/lib/calls/useCopyText';
import { cn } from '@/lib/utils';
import { prettyJson } from './prettyJson';
import { Frames, Preview } from './response/BodyPreview';
import { ExchangeMenu } from './response/ExchangeMenu';
import { ExchangePanel } from './response/ExchangePanel';
import { ResponseSearch } from './response/ResponseSearch';
import type { Exchanges } from './response/useExchanges';

export function ResponsePanel({
  busy,
  error,
  response,
  expanded,
  expand,
  exchanges,
  ask,
  showTests,
}: {
  busy: boolean;
  error?: string;
  response?: ApiResponse;
  expanded: boolean;
  expand: (value: boolean) => void;
  ask?: (kind: 'ask' | 'investigate') => void;
  exchanges?: Exchanges;
  showTests: () => void;
}) {
  const [tab, setTab] = useState('Body');
  const [mode, setMode] = useState('Pretty');
  const copy = useCopyText();
  const result = busy || error ? undefined : response;
  const pretty = result && prettyJson(result.body);
  const [find, search] = useState(false);
  const partial = exchanges?.last?.partial;
  const stream = (result ?? partial)?.headers.find(
    (h) => h.key === 'content-type' && /event-stream|ndjson|json-seq/i.test(h.value),
  )?.value;
  const headers = tab === 'Headers';
  const body = result?.exchange?.binary
    ? undefined
    : mode === 'Pretty' && pretty
      ? pretty
      : result?.body;
  const failed = result && result.status >= 400;
  const investigate = failed || error || result?.outcomes?.some((o) => !o.passed);
  const Status = failed ? CircleAlert : CircleCheck;
  return (
    <section
      onKeyDown={(event) => {
        if ((event.metaKey || event.ctrlKey) && event.key === 'f' && result) {
          event.preventDefault();
          setTab('Body');
          setMode('Pretty');
          search(true);
        }
      }}
      aria-label="Response"
      className="flex min-h-48 flex-[1.1] flex-col border-t"
    >
      <div
        className="flex flex-wrap items-center gap-3 px-5 pt-3 pb-1 text-xs text-muted-foreground tabular-nums"
        aria-live="polite"
      >
        <h3 className="text-sm font-semibold text-foreground">Response</h3>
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
            <span className="grow" />
            {exchanges?.last && (
              <IconButton
                label={exchanges.last.pinned ? 'Remove saved example' : 'Save as example'}
                icon={exchanges.last.pinned ? BookmarkCheck : Bookmark}
                disabled={!exchanges.canPin}
                onClick={() => {
                  if (exchanges.last) exchanges.pin(exchanges.last);
                }}
              />
            )}
          </>
        )}
        {ask && (result || (error && !busy)) && (
          <Button
            size="sm"
            variant="outline"
            onClick={() => ask(investigate ? 'investigate' : 'ask')}
          >
            <Sparkles />
            {investigate ? 'Investigate' : 'Ask about response'}
          </Button>
        )}
        <IconButton
          label={expanded ? 'Restore editor' : 'Expand response'}
          icon={expanded ? Minimize2 : Maximize2}
          disabled={busy && !expanded}
          onClick={() => expand(!expanded)}
        />
      </div>
      {result &&
        exchanges?.last &&
        (exchanges.stale || exchanges.last.pinned || exchanges.entries[0] !== exchanges.last) && (
          <p className="px-5 text-xs text-muted-foreground">
            {exchanges.last.pinned ? 'Pinned example / ' : ''}
            {exchanges.last.method} / {exchanges.last.environment}
            {exchanges.stale
              ? ' / Draft or settings changed'
              : exchanges.entries[0] !== exchanges.last
                ? ' / Earlier response'
                : ''}
          </p>
        )}
      {result && (
        <div className="flex flex-wrap items-center gap-2 border-b px-5 py-1">
          <TabLine
            label="Response"
            look="pill"
            className="mr-auto min-w-0 overflow-x-auto [&_button]:text-[13px]"
            value={tab}
            onChange={setTab}
            tabs={[
              ['Body', 'Body'],
              ['Headers', `Headers ${result.headers.length}`],
              ['Cookies', 'Cookies'],
              ['Timing', 'Timing'],
              ['Compare', 'Compare'],
              ['Tests', 'Tests'],
              ['Console', 'Console'],
            ]}
          />
          {tab === 'Body' && <div className="basis-full" />}
          {tab === 'Body' && (pretty || stream) && (
            <SegmentedControl
              label="Response format"
              value={mode}
              onChange={setMode}
              options={[
                ['Pretty', 'Pretty'],
                ['Raw', 'Raw'],
                ...(pretty ? [['Preview', 'Preview'] as const] : []),
                ...(stream ? [['Stream', 'Stream'] as const] : []),
              ]}
            />
          )}
          {tab === 'Body' && <span className="grow" />}
          {tab === 'Body' && body && (
            <IconButton
              label="Save response"
              icon={Download}
              onClick={(event) => {
                const link = event.currentTarget.ownerDocument.createElement('a');
                const url = URL.createObjectURL(
                  new Blob([body], { type: 'text/plain;charset=utf-8' }),
                );
                link.href = url;
                link.download = 'response.txt';
                link.click();
                setTimeout(() => URL.revokeObjectURL(url), 0);
              }}
            />
          )}
          {(headers || tab === 'Body') && (
            <IconButton
              label={headers ? 'Copy response headers' : 'Copy response'}
              icon={Copy}
              disabled={headers ? !result.headers.length : !body}
              onClick={() =>
                void copy(
                  headers
                    ? result.headers.map((h) => `${h.key}: ${h.value}`).join('\n')
                    : (body ?? ''),
                  headers ? 'response headers' : 'response',
                )
              }
            />
          )}
        </div>
      )}
      <div className="flex min-h-0 flex-1 select-text flex-col overflow-auto px-5 py-2">
        {busy ? (
          exchanges?.cancelFailed ? (
            <ErrorLine>
              Cancellation was not confirmed. The request may still be running. Try Cancel again.
            </ErrorLine>
          ) : (
            <WorkingState>
              {exchanges?.stopping ? 'Cancelling request...' : 'Sending request...'}
            </WorkingState>
          )
        ) : error ? (
          <>
            <ErrorLine>{error}</ErrorLine>
            {partial && stream && (
              <>
                <p className="py-2 text-muted-foreground">Partial stream. Checks did not run.</p>
                <Frames body={partial.body} media={stream} />
              </>
            )}
          </>
        ) : !result ? (
          <CenteredState icon={SendHorizontal} message="Send a request to see the response." />
        ) : headers ? (
          result.headers.length ? (
            <dl className="divide-y text-[13px] [overflow-wrap:anywhere]">
              {result.headers.map(({ key, value }, i) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: HTTP permits repeated response headers.
                <div key={i} className="grid grid-cols-[minmax(0,1fr)_minmax(0,2fr)] gap-3 py-2">
                  <dt className="text-muted-foreground">{key}</dt>
                  <dd className="font-mono">{value}</dd>
                </div>
              ))}
            </dl>
          ) : (
            <CenteredState message="No response headers." />
          )
        ) : tab !== 'Body' ? (
          <ExchangePanel tab={tab} result={result} exchanges={exchanges} />
        ) : result.exchange?.binary ? (
          <CenteredState message="Binary response. Body withheld from history and export." />
        ) : body ? (
          mode === 'Preview' && pretty ? (
            <Preview text={pretty} />
          ) : mode === 'Stream' && stream ? (
            <Frames body={result.body} media={stream} />
          ) : (
            <ResponseSearch
              key={exchanges?.last?.id}
              body={body}
              json={!!pretty}
              find={find}
              search={search}
            />
          )
        ) : (
          <CenteredState message="No response body." />
        )}
      </div>
    </section>
  );
}
