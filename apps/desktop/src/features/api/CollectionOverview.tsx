import type { ApiCollection, ApiRequest, ApiResponse } from '@mesa/core/browser';
import { Plus, Send } from 'lucide-react';
import { useState } from 'react';
import { FilterField } from '@/components/controls/FilterField';
import { IconButton } from '@/components/controls/IconButton';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { CenteredState } from '@/components/status/CenteredState';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Textarea } from '@/components/ui/textarea';
import { cn } from '@/lib/utils';

import { methodColor } from './editor/methodColor';

/** The path alone, as every row of a collection tends to repeat the same host. */
const route = (url: string) => url.replace(/^(?:[a-z]+:\/\/|\{\{)[^/]*(?=\/)/i, '');

/** A collection at a glance: what it is for, and its requests by folder with their last response. */
export function CollectionOverview(props: {
  collection: ApiCollection;
  /** The last response of each request sent, by request id. */
  results: Record<string, ApiResponse>;
  onOpen: (request: ApiRequest) => void;
  onNew: (folder: string) => void;
  onDescription: (value: string) => void;
}) {
  const { collection } = props;
  const [filter, setFilter] = useState('');
  const query = filter.trim().toLowerCase();
  const shown = collection.requests.filter((request) =>
    [request.name, request.method, request.url, request.folder].some((text) =>
      text.toLowerCase().includes(query),
    ),
  );
  // Requests outside a folder come first; folders keep the order of the collection.
  const folders = [...new Set(shown.map((request) => request.folder))].sort(
    (a, b) => Number(a !== '') - Number(b !== ''),
  );
  const add = (
    <Button type="button" variant="outline" size="sm" onClick={() => props.onNew('')}>
      <Plus aria-hidden />
      Add request
    </Button>
  );

  return (
    <div className="mx-auto flex min-h-full w-full max-w-4xl flex-col gap-4 px-6 py-5">
      <Textarea
        aria-label="Collection description"
        placeholder="Add a short description"
        rows={1}
        className="min-h-9 resize-none border-transparent shadow-none hover:border-input dark:bg-transparent"
        value={collection.description}
        onChange={(event) => props.onDescription(event.target.value)}
      />
      {collection.requests.length === 0 ? (
        <div className="flex-1">
          <CenteredState
            icon={Send}
            title="No requests yet"
            message="Add the first request of this collection."
            action={add}
          />
        </div>
      ) : (
        <>
          <div className="flex items-center gap-2">
            <FilterField
              label="Filter requests"
              placeholder="Filter requests"
              value={filter}
              onChange={setFilter}
            />
            {add}
          </div>
          {shown.length === 0 && <Muted role="status">No requests match this filter.</Muted>}
          {folders.map((folder) => {
            const requests = shown.filter((request) => request.folder === folder);
            const name = folder || 'No folder';
            return (
              <FoldGroup
                // A filter opens a folded folder, so a match is never hidden.
                key={`${folder}:${query !== ''}`}
                name={name}
                count={requests.length}
                action={
                  folder && (
                    <IconButton
                      label={`Add request to ${folder}`}
                      icon={Plus}
                      size="icon-xs"
                      onClick={() => props.onNew(folder)}
                    />
                  )
                }
              >
                <ul className="divide-y border-y">
                  {requests.map((request) => (
                    <li key={request.id}>
                      <RequestRow
                        request={request}
                        result={props.results[request.id]}
                        onOpen={() => props.onOpen(request)}
                      />
                    </li>
                  ))}
                </ul>
              </FoldGroup>
            );
          })}
        </>
      )}
    </div>
  );
}

function RequestRow(props: { request: ApiRequest; result?: ApiResponse; onOpen: () => void }) {
  const { request, result } = props;
  return (
    <button
      type="button"
      className="grid w-full grid-cols-[3.75rem_minmax(0,1fr)_minmax(0,1.2fr)_7rem] items-center gap-3 px-1.5 py-2 text-left text-sm hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring"
      onClick={props.onOpen}
    >
      <span
        title={request.method}
        className={cn('truncate font-medium font-mono text-xs', methodColor(request.method))}
      >
        {request.method}
      </span>
      <span title={request.name} className="truncate">
        {request.name}
      </span>
      <span title={request.url} className="truncate font-mono text-muted-foreground text-xs">
        {route(request.url)}
      </span>
      {result && (
        <span
          title="Last response"
          className="flex justify-end gap-2 whitespace-nowrap text-muted-foreground text-xs tabular-nums"
        >
          <span
            className={cn(
              result.status >= 200 && result.status < 300 && 'text-state-done',
              result.status >= 400 && 'text-state-failed',
            )}
          >
            {result.status}
          </span>
          <span>{Math.round(result.elapsedMs)} ms</span>
        </span>
      )}
    </button>
  );
}
