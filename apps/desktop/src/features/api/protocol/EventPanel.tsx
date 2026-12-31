import type { ApiEvent } from '@mesa/core/browser';
import { SendHorizontal } from 'lucide-react';
import { CenteredState } from '@/components/status/CenteredState';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Muted } from '@/components/text/Muted';
import { Catalog, isCatalog, type Offer } from './Catalog';
import { RowsTable } from './RowsTable';

function Result({ event, use }: { event: ApiEvent; use: (offer: Offer) => void }) {
  if (isCatalog(event)) return <Catalog event={event} use={use} />;
  switch (event.type) {
    case 'rows':
      return <RowsTable event={event} />;
    case 'delta':
      return <pre>{event.text}</pre>;
    case 'ai':
      return (
        <>
          <ErrorLine>{event.error}</ErrorLine>
          {event.text !== undefined && <pre>{event.text}</pre>}
          {event.matches === false && <ErrorLine>Expected text missing</ErrorLine>}
          {event.usage && (
            <Muted>
              {[
                event.model,
                event.usage.input !== null && `${event.usage.input} tokens in`,
                event.usage.output !== null && `${event.usage.output} tokens out`,
                event.stopReason && `stopped by ${event.stopReason}`,
              ]
                .filter(Boolean)
                .join(', ')}
            </Muted>
          )}
        </>
      );
    case 'connected':
      return <Muted>Connected</Muted>;
    case 'puback':
      return <Muted>Broker acknowledged #{event.messageSequence}</Muted>;
    case 'closed':
      return <Muted>Peer disconnected {event.code}</Muted>;
    case 'grpc':
      return (
        <>
          <Muted>gRPC OK ({event.code})</Muted>
          {!!event.headers.length && <p>Headers - {event.headers.join(', ')}</p>}
          {!!event.trailers.length && <p>Trailers - {event.trailers.join(', ')}</p>}
        </>
      );
    case 'message':
      return (
        <>
          <div className="flex flex-wrap gap-3">
            <span className="font-mono">
              #{event.sequence} {event.direction}
            </span>
            {event.binaryBytes !== undefined && <Muted>Binary ({event.binaryBytes} bytes)</Muted>}
            {event.qos !== undefined && (
              <Muted>
                QoS {event.qos}
                {event.retained ? ', retained' : ''}
              </Muted>
            )}
            {event.offset !== undefined && <Muted>Offset {event.offset}</Muted>}
            {event.receivedAt !== undefined && (
              <Muted>{new Date(event.receivedAt).toISOString().slice(11)}</Muted>
            )}
            {!event.matches && <span className="text-state-failed">Expected text missing</span>}
          </div>
          {event.binaryBytes === undefined && (
            <pre>
              {typeof event.data === 'string' ? event.data : JSON.stringify(event.data, null, 2)}
            </pre>
          )}
        </>
      );
    case 'status':
      return (
        <div className="flex gap-3 text-xs">
          <span className={event.status >= 400 ? 'text-state-failed' : 'font-semibold'}>
            HTTP {event.status}
          </span>
          <span className="truncate text-muted-foreground">{event.contentType}</span>
        </div>
      );
    case 'graphql':
      return (
        <>
          <h4 className="font-medium">Data</h4>
          <pre>{JSON.stringify(event.data, null, 2)}</pre>
          {!!event.errors?.length && (
            <>
              <ErrorLine>GraphQL errors ({event.errors.length})</ErrorLine>
              <pre>{JSON.stringify(event.errors, null, 2)}</pre>
            </>
          )}
        </>
      );
    case 'mcp':
      return (
        <>
          <Muted className="font-mono">{event.method}</Muted>
          {event.failed && <ErrorLine>The server reported an error</ErrorLine>}
          <pre>{JSON.stringify(event.result, null, 2)}</pre>
        </>
      );
    case 'soap':
      return (
        <>
          {event.fault && <ErrorLine>SOAP fault</ErrorLine>}
          <pre>{event.xml}</pre>
        </>
      );
    case 'event': {
      const at = new Date(event.receivedAt).toISOString();
      return (
        <>
          <div className="flex flex-wrap gap-3 text-muted-foreground">
            <span className="font-mono text-foreground">
              #{event.sequence} {event.name}
            </span>
            <time dateTime={at}>{at.slice(11)}</time>
            {event.id && <span>ID {event.id}</span>}
            {event.retryMs !== null && <span>Retry {event.retryMs} ms</span>}
            {!event.matches && <span className="text-state-failed">Unexpected event</span>}
          </div>
          <pre>{event.data}</pre>
        </>
      );
    }
  }
}

export function EventPanel({
  events,
  state,
  error,
  pendingAck,
  use,
}: {
  events: ApiEvent[];
  state: string;
  error: string;
  pendingAck: boolean;
  use: (offer: Offer) => void;
}) {
  const replies = events.filter(
    (event) =>
      event.type === 'event' || (event.type === 'message' && event.direction === 'Received'),
  );
  const missed = replies.filter((event) => 'matches' in event && !event.matches).length;
  return (
    <section
      aria-label="Protocol events"
      className="flex min-h-44 flex-1 flex-col border-t bg-background"
    >
      <div
        className="flex flex-wrap items-center gap-x-3 gap-y-1 bg-panel px-5 py-2"
        aria-live="polite"
      >
        <h3 className="font-semibold">Events</h3>
        <Muted>{state}</Muted>
        {state !== 'Running' && missed > 0 && (
          <span className="text-state-failed">
            {missed} of {replies.length} replies did not match
          </span>
        )}
        {pendingAck && (
          <Muted>
            {state === 'Running'
              ? 'Waiting for broker acknowledgement'
              : 'Publish unconfirmed. Check the broker before resending.'}
          </Muted>
        )}
      </div>
      <div className="flex-1 overflow-auto px-5 text-[13px] [overflow-wrap:anywhere] [&_pre]:whitespace-pre-wrap">
        {events.length === 0 && !error && (
          <CenteredState
            icon={state === 'Ready' ? SendHorizontal : undefined}
            message={
              state === 'Ready'
                ? 'Start a request to see events.'
                : state === 'Running'
                  ? 'Waiting for the first event...'
                  : 'No events received.'
            }
          />
        )}
        <ol className="divide-y">
          {events.map((event) => (
            <li
              className="space-y-1 py-2"
              key={
                event.type === 'puback'
                  ? `ack-${event.messageSequence}`
                  : 'sequence' in event
                    ? (event.sequence ?? event.type)
                    : event.type
              }
            >
              <Result event={event} use={use} />
            </li>
          ))}
        </ol>
        <ErrorLine className="py-2">{error}</ErrorLine>
      </div>
    </section>
  );
}
