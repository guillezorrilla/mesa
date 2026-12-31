import type { ApiEvent, ApiProtocol, ApiRequest } from '@mesa/core/browser';
import { useId } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { acceptsMessages } from '../client';
import { AiFields } from './AiFields';
import { DataFields } from './DataFields';
import { KafkaFields } from './KafkaFields';
import { McpFields } from './McpFields';
import { MqttFields } from './MqttFields';

const envelopes = {
  '1.1': 'http://schemas.xmlsoap.org/soap/envelope/',
  '1.2': 'http://www.w3.org/2003/05/soap-envelope',
};

const bodies: Partial<Record<ApiProtocol['kind'], { label: string; example: string }>> = {
  AI: { label: 'Prompt', example: 'What the model is asked' },
  Data: { label: 'SQL statement', example: 'SELECT * FROM ships' },
};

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
  const socket = acceptsMessages(client);
  const version = (client.kind === 'SOAP' && client.version) || '1.1';
  const envelope = `<s:Envelope xmlns:s="${envelopes[version]}">
  <s:Body>
  </s:Body>
</s:Envelope>`;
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
      {client.kind === 'Kafka' && (
        <KafkaFields
          client={client}
          update={update}
          body={request.body}
          edit={(body) => onChange({ ...request, body })}
        />
      )}
      {client.kind === 'GraphQL' && (
        <label className="grid gap-1" htmlFor={`${id}stream`}>
          Response
          <NativeSelect
            id={`${id}stream`}
            aria-label="GraphQL response"
            value={client.stream ? 'Stream' : 'JSON'}
            onChange={(e) => update({ ...client, stream: e.target.value === 'Stream' })}
          >
            <option>JSON</option>
            <option value="Stream">Subscription</option>
          </NativeSelect>
          {client.stream && (
            <span className="text-muted-foreground">
              Over SSE with an HTTP URL, or over a WebSocket with a ws or wss URL.
            </span>
          )}
        </label>
      )}
      {client.kind === 'MCP' && (
        <McpFields
          client={client}
          body={request.body}
          onChange={(client, body) => onChange({ ...request, client, body })}
        />
      )}
      {client.kind === 'SOAP' && (
        <label htmlFor={`${id}-soap-version`} className="grid gap-1">
          SOAP version
          <NativeSelect
            id={`${id}-soap-version`}
            aria-label="SOAP version"
            value={version}
            onChange={(e) =>
              update({ ...client, version: e.target.value === '1.2' ? '1.2' : '1.1' })
            }
          >
            <option>1.1</option>
            <option>1.2</option>
          </NativeSelect>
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
              placeholder="Leave empty to ask the server, or paste a self-contained .proto file"
              value={client.schema}
              onChange={(e) => update({ ...client, schema: e.target.value })}
            />
          </label>
          <label htmlFor={`${id}rpc`} className="grid gap-1">
            RPC method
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
      {client.kind === 'WebSocket' && (
        <label htmlFor={`${id}format`} className="grid gap-1">
          Outgoing frames
          <NativeSelect
            id={`${id}format`}
            aria-label="Outgoing frames"
            value={client.binary ? 'binary' : 'text'}
            onChange={(e) => update({ ...client, binary: e.target.value === 'binary' })}
          >
            <option value="text">Text</option>
            <option value="binary">Binary from base64</option>
          </NativeSelect>
        </label>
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
      {client.kind === 'MQTT' && <MqttFields client={client} update={update} />}
      {client.kind === 'AI' && <AiFields client={client} update={update} />}
      {client.kind === 'Data' && <DataFields client={client} update={update} />}
      {(socket ||
        client.kind === 'gRPC' ||
        client.kind === 'AI' ||
        (client.kind === 'Kafka' && client.operation === 'Consume')) && (
        <label htmlFor={`${id}expected`} className="grid gap-1">
          Expected text in each reply
          <Input
            id={`${id}expected`}
            aria-label="Expected text"
            placeholder="Any text"
            value={client.expected ?? ''}
            onChange={(e) => update({ ...client, expected: e.target.value })}
          />
        </label>
      )}
      {client.kind !== 'SSE' && client.kind !== 'Kafka' && client.kind !== 'MCP' && (
        <label htmlFor={`${id}-request-body`} className="grid gap-1">
          {client.kind === 'SOAP'
            ? `SOAP ${version} envelope`
            : socket
              ? 'Send on connect (optional)'
              : client.kind === 'gRPC'
                ? 'Request JSON, one message per line for client streams'
                : (bodies[client.kind]?.label ?? 'GraphQL operation')}
          <Textarea
            className="min-h-28 font-mono"
            spellCheck={false}
            id={`${id}-request-body`}
            aria-label="Request body"
            placeholder={
              client.kind === 'SOAP'
                ? envelope
                : socket
                  ? client.kind === 'WebSocket' && client.binary
                    ? 'Padded base64'
                    : 'Text message'
                  : client.kind === 'gRPC'
                    ? '{}'
                    : (bodies[client.kind]?.example ??
                      'Write an operation or insert one from Schema')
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
