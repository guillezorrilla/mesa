import type { ApiEvent, ApiProtocol, ApiRequest } from '@mesa/core/browser';
import { useId } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';

const envelope = `<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/">
  <s:Body>
  </s:Body>
</s:Envelope>`;

export function ProtocolFields({
  client,
  request,
  onChange,
  last,
}: {
  client: ApiProtocol;
  request: ApiRequest;
  onChange: (request: ApiRequest) => void;
  last?: ApiEvent;
}) {
  const id = useId();
  const socket = 'expected' in client;
  const update = (next: ApiProtocol) => onChange({ ...request, client: next });
  return (
    <>
      {client.kind === 'GraphQL' && (
        <label htmlFor={`${id}-operation-name`} className="grid gap-1">
          Operation name
          <Input
            id={`${id}-operation-name`}
            aria-label="Operation name"
            value={client.operationName}
            placeholder="Optional for one operation"
            onChange={(e) => update({ ...client, operationName: e.target.value })}
          />
        </label>
      )}
      {client.kind === 'SOAP' && (
        <label htmlFor={`${id}-soap-action`} className="grid gap-1">
          SOAP action
          <Input
            id={`${id}-soap-action`}
            aria-label="SOAP action"
            value={client.action}
            placeholder="urn:ListShips"
            onChange={(e) => update({ ...client, action: e.target.value })}
          />
        </label>
      )}
      {client.kind === 'gRPC' && (
        <>
          <label htmlFor={`${id}proto`} className="grid gap-1">
            Protobuf contract
            <Textarea
              id={`${id}proto`}
              aria-label="Protobuf contract"
              className="max-h-52 font-mono"
              spellCheck={false}
              placeholder="Paste a self-contained .proto file without imports"
              value={client.schema}
              onChange={(e) => update({ ...client, schema: e.target.value })}
            />
          </label>
          <label htmlFor={`${id}rpc`} className="grid gap-1">
            Unary or server-streaming method
            <Input
              id={`${id}rpc`}
              aria-label="RPC method"
              placeholder="fleet.Ships/List"
              value={client.method}
              onChange={(e) => update({ ...client, method: e.target.value })}
            />
          </label>
        </>
      )}
      {client.kind === 'Socket.IO' && (
        <label htmlFor={`${id}event`} className="grid gap-1">
          Event to emit
          <Input
            id={`${id}event`}
            aria-label="Event to emit"
            placeholder="ship"
            value={client.event}
            onChange={(e) => update({ ...client, event: e.target.value })}
          />
          <span className="text-muted-foreground">
            Socket.IO 4 over WebSocket, default namespace. Replies include the event name.
          </span>
        </label>
      )}
      {client.kind === 'MQTT' && (
        <label htmlFor={`${id}topic`} className="grid gap-1">
          Subscribe and publish to
          <Input
            id={`${id}topic`}
            aria-label="MQTT topic"
            placeholder="fleet/ships"
            value={client.topic}
            onChange={(e) => update({ ...client, topic: e.target.value })}
          />
          <span className="text-muted-foreground">
            Anonymous MQTT 3.1.1, QoS 0. Publishes are not retained.
          </span>
        </label>
      )}
      {socket && (
        <label htmlFor={`${id}expected`} className="grid gap-1">
          Expected text in each reply
          <Input
            id={`${id}expected`}
            aria-label="Expected text"
            placeholder="Any text"
            value={client.expected}
            onChange={(e) => update({ ...client, expected: e.target.value })}
          />
        </label>
      )}
      {client.kind !== 'SSE' && (
        <label htmlFor={`${id}-request-body`} className="grid gap-1">
          {client.kind === 'SOAP'
            ? 'SOAP 1.1 envelope'
            : socket
              ? 'Send on connect (optional)'
              : client.kind === 'gRPC'
                ? 'Request message (JSON)'
                : 'GraphQL operation'}
          <Textarea
            className="min-h-28 font-mono"
            spellCheck={false}
            id={`${id}-request-body`}
            aria-label="Request body"
            placeholder={
              client.kind === 'SOAP'
                ? envelope
                : socket
                  ? 'Text message'
                  : client.kind === 'gRPC'
                    ? '{}'
                    : 'Write a query or insert one from Schema'
            }
            value={request.body}
            onChange={(e) => onChange({ ...request, body: e.target.value })}
          />
        </label>
      )}
      {client.kind === 'SOAP' && !request.body && (
        <Button
          variant="outline"
          size="sm"
          onClick={() => onChange({ ...request, body: envelope })}
        >
          Insert envelope
        </Button>
      )}
      {client.kind === 'GraphQL' && (
        <label htmlFor={`${id}-graphql-variables`} className="grid gap-1">
          Variables (JSON)
          <Textarea
            id={`${id}-graphql-variables`}
            aria-label="GraphQL variables"
            className="font-mono"
            spellCheck={false}
            value={client.variables}
            onChange={(e) => update({ ...client, variables: e.target.value })}
          />
          <span className="text-muted-foreground">
            Variables are saved. Use Authorization for credentials.
          </span>
        </label>
      )}
      {client.kind === 'SSE' && (
        <>
          <label htmlFor={`${id}-expected-event`} className="grid gap-1">
            Expected event
            <Input
              id={`${id}-expected-event`}
              aria-label="Expected event"
              placeholder="Any event"
              value={client.eventName}
              onChange={(e) => update({ ...client, eventName: e.target.value })}
            />
          </label>
          <label htmlFor={`${id}-last-event-id`} className="grid gap-1">
            Last event ID
            <Input
              id={`${id}-last-event-id`}
              aria-label="Last event ID"
              placeholder="Start without an ID"
              value={client.lastEventId}
              onChange={(e) => update({ ...client, lastEventId: e.target.value })}
            />
          </label>
          {last?.type === 'event' && last.id && (
            <Button
              size="sm"
              variant="outline"
              onClick={() => update({ ...client, lastEventId: last.id })}
            >
              Use last received ID
            </Button>
          )}
          <p className="text-muted-foreground">
            Reconnect manually. Each stream stops at 500 events or 4 MiB.
          </p>
        </>
      )}
    </>
  );
}
