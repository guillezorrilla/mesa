import type { ApiResponse } from '@mesa/core/browser';
import { Copy, Download, Search, SendHorizontal } from 'lucide-react';
import { type ComponentProps, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { TabLine } from '@/components/controls/TabLine';
import { CenteredState } from '@/components/status/CenteredState';
import { ErrorLine } from '@/components/status/ErrorLine';
import { WorkingState } from '@/components/status/WorkingState';
import { NativeSelect } from '@/components/ui/native-select';
import { useCopyText } from '@/lib/calls/useCopyText';
import { cn } from '@/lib/utils';
import { prettyJson } from './prettyJson';
import { Frames, Preview } from './response/BodyPreview';
import { ExchangePanel } from './response/ExchangePanel';
import { ResponseHeader } from './response/ResponseHeader';
import { ResponseSearch } from './response/ResponseSearch';

export function ResponsePanel({
  busy,
  error,
  response,
  exchanges,
  ...actions
}: Omit<ComponentProps<typeof ResponseHeader>, 'result'> & { response?: ApiResponse }) {
  const [tab, setTab] = useState('Body');
  const [preferred, setMode] = useState('Pretty');
  const copy = useCopyText();
  const result = busy || error ? undefined : response;
  const pretty = result && prettyJson(result.body);
  const [find, search] = useState(false);
  const partial = exchanges?.last?.partial;
  const stream = (result ?? partial)?.headers.find(
    (h) => h.key === 'content-type' && /event-stream|ndjson|json-seq/i.test(h.value),
  )?.value;
  const headers = tab === 'Headers';
  const formats = ['Pretty', 'Raw'];
  if (pretty) formats.push('Preview');
  if (stream) formats.push('Stream');
  const mode = formats.includes(preferred) ? preferred : 'Pretty';
  const body = result?.exchange?.binary
    ? undefined
    : mode === 'Pretty' && pretty
      ? pretty
      : result?.body;
  function openSearch() {
    setTab('Body');
    if (mode !== 'Raw') setMode('Pretty');
    search(true);
  }
  return (
    <section
      onKeyDown={(event) => {
        if ((event.metaKey || event.ctrlKey) && event.key === 'f' && body) {
          event.preventDefault();
          openSearch();
        }
      }}
      aria-label="Response"
      className={cn(
        '@container flex min-w-0 flex-[1.1] flex-col overflow-auto border-t',
        actions.expanded ? 'min-h-0' : 'min-h-48',
      )}
    >
      <ResponseHeader
        result={result}
        busy={busy}
        error={error}
        exchanges={exchanges}
        {...actions}
      />
      {result && (
        <div className="flex shrink-0 flex-wrap items-center gap-x-2 gap-y-1 px-5 text-xs text-muted-foreground">
          <TabLine
            label="Response"
            look="pill"
            className="-mx-5 min-w-0 basis-[calc(100%+2.5rem)] gap-4 overflow-x-auto border-b px-5 py-1 [&_button]:h-7 [&_button]:px-2 [&_button]:text-[13px] [&_button]:focus-visible:ring-inset"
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
          {tab === 'Body' && body && (pretty || stream) && (
            <>
              <div>
                <NativeSelect
                  aria-label="Response format"
                  size="sm"
                  className="border-0 pl-1.5 text-[13px] shadow-none dark:bg-transparent"
                  value={mode}
                  onChange={(event) => {
                    setMode(event.target.value);
                    search(false);
                  }}
                >
                  {formats.map((format) => (
                    <option key={format}>{format}</option>
                  ))}
                </NativeSelect>
              </div>
              {pretty && 'JSON'}
            </>
          )}
          {(headers || tab === 'Body') && <span className="grow" />}
          {tab === 'Body' && body && !find && (
            <IconButton label="Find in response" icon={Search} onClick={openSearch} />
          )}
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
      <div className="flex min-h-24 flex-1 select-text flex-col overflow-auto px-5 py-2 text-[13px] [overflow-wrap:anywhere]">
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
