import type { ApiResponse } from '@mesa/core/browser';
import { Copy, Download, ListFilter, Search, SendHorizontal } from 'lucide-react';
import { type ComponentProps, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { TabLine } from '@/components/controls/TabLine';
import { CenteredState } from '@/components/status/CenteredState';
import { ErrorLine } from '@/components/status/ErrorLine';
import { WorkingState } from '@/components/status/WorkingState';
import { NativeSelect } from '@/components/ui/native-select';
import { useCopyText } from '@/lib/calls/useCopyText';
import { useSaveText } from '@/lib/calls/useSaveText';
import { cn } from '@/lib/utils';
import { prettyJson } from './prettyJson';
import { Frames, Preview } from './response/BodyPreview';
import { ExchangePanel } from './response/ExchangePanel';
import { HeaderList } from './response/HeaderList';
import { ResponseFilter } from './response/ResponseFilter';
import { ResponseHeader } from './response/ResponseHeader';
import { ResponseSearch } from './response/ResponseSearch';
import { TransportNotice } from './response/TransportNotice';

export function ResponsePanel({
  busy,
  error,
  response,
  exchanges,
  ...actions
}: Omit<ComponentProps<typeof ResponseHeader>, 'result'> & { response?: ApiResponse }) {
  const [selected, setTab] = useState('Body');
  const [preferred, setMode] = useState('Pretty');
  const copy = useCopyText();
  const save = useSaveText();
  const partial = !busy && error ? exchanges?.last?.partial : undefined;
  const result = busy || error ? partial : response;
  const tabs = (
    [
      ['Body', 'Body'],
      ['Headers', `Headers ${result?.headers.length ?? 0}`],
      ['Cookies', 'Cookies'],
      ['Timing', 'Timing'],
      ['Compare', 'Compare'],
      ['Tests', 'Tests'],
      ['Console', 'Console'],
    ] as const
  ).filter(([name]) => !partial || !['Cookies', 'Compare', 'Tests'].includes(name));
  const tab = tabs.some(([name]) => name === selected) ? selected : 'Body';
  const pretty = !partial && result && prettyJson(result.body);
  const [find, search] = useState(false);
  const [filtering, filter] = useState(false);
  const stream = result?.headers.find(
    (h) => h.key === 'content-type' && /event-stream|ndjson|json-seq/i.test(h.value),
  )?.value;
  const headers = tab === 'Headers';
  const formats = ['Pretty', 'Raw'];
  if (pretty) formats.push('Preview');
  if (stream && !partial) formats.push('Stream');
  const mode = formats.includes(preferred) ? preferred : 'Pretty';
  const body = result?.exchange?.binary
    ? undefined
    : mode === 'Pretty' && pretty
      ? pretty
      : result?.body;
  function openSearch() {
    filter(false);
    setTab('Body');
    if (partial) setMode('Raw');
    else if (mode !== 'Raw') setMode('Pretty');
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
        result={partial ? undefined : result}
        busy={busy}
        error={error}
        exchanges={exchanges}
        {...actions}
      />
      {!busy && error && (
        <TransportNotice
          error={error}
          partial={partial}
          onSettings={() => actions.openTab('Settings')}
        />
      )}
      {result && (
        <div className="flex shrink-0 flex-wrap items-center gap-x-2 gap-y-1 px-5 text-xs text-muted-foreground">
          <TabLine
            label="Response"
            look="pill"
            className="-mx-5 min-w-0 basis-[calc(100%+2.5rem)] gap-4 overflow-x-auto border-b px-5 py-1 [&_button]:h-7 [&_button]:px-2 [&_button]:text-[13px] [&_button]:focus-visible:ring-inset"
            value={tab}
            onChange={setTab}
            tabs={tabs}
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
              {pretty ? 'JSON' : 'Stream'}
            </>
          )}
          {(headers || tab === 'Body') && <span className="grow" />}
          {tab === 'Body' && body && !partial && (
            <IconButton
              label="Filter response"
              icon={ListFilter}
              active={filtering}
              onClick={() => {
                search(false);
                filter(!filtering);
              }}
            />
          )}
          {tab === 'Body' && body && !find && (
            <IconButton label="Find in response" icon={Search} onClick={openSearch} />
          )}
          {tab === 'Body' && body && (
            <IconButton
              label="Save response"
              icon={Download}
              onClick={() => void save('response.txt', body)}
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
        ) : !result ? (
          error ? null : (
            <CenteredState icon={SendHorizontal} message="Send a request to see the response." />
          )
        ) : headers ? (
          result.headers.length ? (
            <HeaderList headers={result.headers} />
          ) : (
            <CenteredState message="No response headers." />
          )
        ) : tab !== 'Body' ? (
          <ExchangePanel tab={tab} result={result} exchanges={exchanges} />
        ) : result.exchange?.binary ? (
          <CenteredState message="Binary response. Body withheld from history and export." />
        ) : body && result && filtering && !partial ? (
          <ResponseFilter
            key={exchanges?.last?.id}
            body={result.body}
            close={() => filter(false)}
          />
        ) : body ? (
          mode === 'Preview' && pretty ? (
            <Preview text={pretty} />
          ) : (mode === 'Stream' || (partial && mode === 'Pretty' && !find)) && stream ? (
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
