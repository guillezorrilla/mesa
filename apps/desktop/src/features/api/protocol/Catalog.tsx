import type { ApiEvent, ApiRpc } from '@mesa/core/browser';
import { Button } from '@/components/ui/button';

export type Offer = { schema: string } | { rpc: ApiRpc } | { table: string };

const isSchema = (data: unknown) => !!data && typeof data === 'object' && '__schema' in data;

/** Whether an event says what the server offers, instead of answering a request. */
export const isCatalog = (event: ApiEvent) =>
  event.type === 'tables' ||
  event.type === 'methods' ||
  (event.type === 'graphql' && isSchema(event.data));

const streams = (rpc: ApiRpc) =>
  rpc.clientStreaming && rpc.serverStreaming
    ? 'Streams both ways'
    : rpc.clientStreaming
      ? 'Client stream'
      : rpc.serverStreaming
        ? 'Server stream'
        : 'One reply';

/** What a server offers, each part ready to put in the request. */
export function Catalog({ event, use }: { event: ApiEvent; use: (offer: Offer) => void }) {
  if (event.type === 'graphql')
    return (
      <div className="flex items-center gap-3">
        <p className="min-w-0 flex-1">The server sent its schema.</p>
        <Button
          size="sm"
          variant="secondary"
          onClick={() => use({ schema: JSON.stringify(event.data) })}
        >
          Use this schema
        </Button>
      </div>
    );
  const rows =
    event.type === 'tables'
      ? event.tables.map((table) => ({
          name: table.name,
          about: table.columns.map((column) => `${column.name} ${column.type}`).join(', '),
          offer: { table: table.name },
        }))
      : event.type === 'methods'
        ? event.methods.map((rpc) => ({ name: rpc.name, about: streams(rpc), offer: { rpc } }))
        : [];
  if (!rows.length) return <p>The server lists nothing here.</p>;
  return (
    <ul className="divide-y">
      {rows.map(({ name, about, offer }) => (
        <li key={name} className="flex items-center gap-3 py-2">
          <div className="min-w-0 flex-1">
            <p className="font-mono">{name}</p>
            <p className="text-muted-foreground">{about}</p>
          </div>
          <Button
            size="sm"
            variant="secondary"
            aria-label={`Use ${name}`}
            onClick={() => use(offer)}
          >
            Use
          </Button>
        </li>
      ))}
    </ul>
  );
}
