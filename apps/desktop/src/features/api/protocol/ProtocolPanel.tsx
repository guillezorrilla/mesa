import type {
  ApiCollection,
  ApiConnection,
  ApiPair,
  ApiProtocol,
  ApiRequest,
} from '@mesa/core/browser';
import { SendHorizontal, Square } from 'lucide-react';
import { useState } from 'react';
import { TabLine } from '@/components/controls/TabLine';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { SettingSection } from '@/features/settings/SettingSection';
import { usePlace } from '@/lib/place/usePlace';
import { AuthorizationPanel } from '../editor/AuthorizationPanel';
import { DescriptionField } from '../editor/DescriptionField';
import { PairTable } from '../editor/PairTable';
import { SendDialog } from '../editor/SendDialog';
import { sendDetails } from '../editor/send/sendDetails';
import { TimeoutRow } from '../editor/TimeoutRow';
import { UrlField } from '../editor/UrlField';
import { acceptsMessages, protocolScheme } from './client';
import { EventPanel } from './EventPanel';
import { ProtocolFields } from './ProtocolFields';
import { SchemaPanel } from './SchemaPanel';
import { useProtocol } from './useProtocol';

export function ProtocolPanel({
  request,
  collection,
  client,
  variables,
  onChange,
}: {
  request: ApiRequest;
  collection: ApiCollection;
  client: ApiProtocol;
  variables: ApiPair[];
  onChange: (request: ApiRequest) => void;
}) {
  const remote = usePlace().machine;
  const [tab, setTab] = useState('request');
  const [prompt, setPrompt] = useState(false);
  const run = useProtocol(() => setPrompt(true));
  const socket = acceptsMessages(client);
  const protocol = protocolScheme(client);
  const broker = client.kind === 'MQTT' || client.kind === 'Kafka';
  const streaming = client.kind === 'SSE' || socket;
  const stopping = run.state === 'Stopping';
  const busy = run.state === 'Running' || stopping;
  const outgoing =
    client.kind === 'Kafka' && client.operation === 'Consume' ? { ...request, body: '' } : request;
  const { names, inherited, scheme } = sendDetails(outgoing, variables, collection.authorization);
  const supported =
    inherited && (typeof inherited[1] !== 'string' || inherited[1] === 'none')
      ? inherited
      : undefined;
  const needsAuth =
    !!scheme || request.auth === 'blocked' || (request.auth === 'inherit' && !supported);
  const problem =
    broker && (request.auth || request.headers.some((h) => h.enabled))
      ? 'This broker requires No auth and no enabled headers.'
      : needsAuth
        ? 'Choose a header in Authorization or select No auth.'
        : request.bodyDraft?.mode === 'binary' || request.bodyDraft?.mode === 'form-data'
          ? 'File and multipart bodies require an HTTP request.'
          : request.runnerHooks || request.requiresScript
            ? 'This protocol client cannot run request scripts or hooks.'
            : undefined;
  const submit = (extra: ApiPair[] = [], connection?: ApiConnection) =>
    void run.send(outgoing, variables, extra, collection.authorization, connection);
  const disabled = !!problem || !request.url.trim();
  const update = (next: ApiProtocol) => onChange({ ...request, client: next });
  const headers = (headers: ApiPair[]) => onChange({ ...request, headers });
  const last = run.events.at(-1);
  const label = {
    GraphQL: 'Operation',
    MCP: 'Call',
    SOAP: 'Envelope',
    gRPC: 'RPC',
    SSE: 'Stream',
    WebSocket: 'Messages',
    'Socket.IO': 'Messages',
    MQTT: 'Messages',
    Kafka: 'Records',
  };
  const tabs: [string, string][] = [
    ['docs', 'Docs'],
    ['request', label[client.kind]],
  ];
  if (client.kind === 'GraphQL') tabs.push(['schema', 'Schema']);
  if (!broker || request.auth || request.headers.length || tab === 'auth' || tab === 'headers')
    tabs.push(
      ['auth', 'Authorization'],
      ['headers', client.kind === 'gRPC' ? 'Metadata' : 'Headers'],
    );
  tabs.push(['settings', 'Settings']);

  if (remote)
    return (
      <ErrorLine className="px-5">
        Open API Studio on This Mac to use local protocol clients.
      </ErrorLine>
    );
  return (
    <div className="@container/protocol flex min-h-0 min-w-0 flex-1 flex-col overflow-auto">
      <form
        className="flex shrink-0 flex-col gap-2 px-5 pb-2 @sm/protocol:flex-row"
        onSubmit={(e) => {
          e.preventDefault();
          if (busy || disabled) return;
          if (names.length) setPrompt(true);
          else submit();
        }}
      >
        <div
          inert={busy}
          className="flex min-w-0 items-center @sm/protocol:flex-1 rounded-lg border border-input bg-background focus-within:border-state-working"
        >
          <span className="px-3 font-medium">{client.kind}</span>
          <UrlField
            url={request.url}
            variables={variables}
            onChange={(url) => onChange({ ...request, url })}
          />
        </div>
        {busy ? (
          <Button
            type="button"
            variant="outline"
            size="lg"
            className="h-11 rounded-lg"
            disabled={stopping}
            onClick={run.cancel}
          >
            <Square />
            {stopping ? 'Stopping...' : streaming ? 'Disconnect' : 'Cancel'}
          </Button>
        ) : (
          <Button type="submit" size="lg" className="h-11 rounded-lg" disabled={disabled}>
            <SendHorizontal />
            {client.kind === 'Kafka' ? client.operation : streaming ? 'Connect' : 'Send'}
          </Button>
        )}
      </form>
      <div className="px-5 pb-2 text-xs text-muted-foreground">
        {protocol
          ? `Use ${protocol}// with a loopback IP.`
          : client.kind === 'gRPC'
            ? 'Use an HTTP origin with a loopback IP.'
            : 'Loopback IPs only on this Mac.'}{' '}
        No redirects. Timeout {request.settings.timeoutMs / 1000} s.
      </div>
      {problem && <ErrorLine className="px-5">{problem}</ErrorLine>}
      <TabLine
        label="Protocol request"
        look="pill"
        className="shrink-0 overflow-x-auto border-b px-5 py-1"
        tabs={tabs}
        value={tab}
        onChange={setTab}
      />
      <div
        role="tabpanel"
        aria-label="Protocol request"
        inert={busy}
        className="@container/fields min-h-44 flex-1 space-y-3 overflow-auto px-5 py-3 text-[13px]"
      >
        {tab === 'auth' && (
          <AuthorizationPanel
            headersOnly
            headers={request.headers}
            auth={needsAuth ? 'blocked' : request.auth}
            inherited={
              supported
                ? `Using ${supported[0] || collection.name}${supported[1] === 'none' ? ' (No auth)' : ''}`
                : undefined
            }
            onChange={(headers, auth) => onChange({ ...request, headers, auth })}
          />
        )}
        {tab === 'headers' && <PairTable rows={request.headers} onChange={headers} />}
        {tab === 'schema' && client.kind === 'GraphQL' && (
          <SchemaPanel
            source={client.schema}
            edit={(schema) => update({ ...client, schema })}
            blank={
              !request.body.trim() &&
              !client.operationName.trim() &&
              ['', '{}'].includes(client.variables.trim())
            }
            insert={(query) => {
              onChange({
                ...request,
                body: query.body,
                client: {
                  ...client,
                  operationName: query.name,
                  stream: query.body.startsWith('subscription '),
                  variables: JSON.stringify(query.variables, null, 2),
                },
              });
              setTab('request');
            }}
          />
        )}
        {tab === 'docs' && (
          <DescriptionField
            value={request.description}
            onChange={(description) => onChange({ ...request, description })}
          />
        )}
        {tab === 'settings' && (
          <SettingSection
            id="protocol"
            title="Connection"
            description=""
            note="Redirects, proxies, certificates and cookies apply to HTTP requests only."
          >
            <TimeoutRow
              settings={request.settings}
              description={
                streaming
                  ? 'Covers connecting and the whole session. Mesa disconnects when it runs out.'
                  : 'Covers connecting and the whole reply.'
              }
              onChange={(settings) => onChange({ ...request, settings })}
            />
          </SettingSection>
        )}
        {tab === 'request' && (
          <ProtocolFields client={client} request={request} onChange={onChange} last={last} />
        )}
      </div>
      {socket && run.state === 'Running' && run.connected && (
        <form
          className="flex flex-col gap-2 px-5 pb-3 @sm/protocol:flex-row"
          action={async (form) => {
            await run.message(String(form.get('message')));
          }}
        >
          <Input
            aria-label="Live message"
            name="message"
            placeholder={
              client.kind === 'WebSocket' && client.binary
                ? 'Send padded base64'
                : 'Send text without saving it'
            }
            autoComplete="off"
            spellCheck={false}
            required
          />
          <Button type="submit" disabled={run.pendingAck}>
            Send message
          </Button>
        </form>
      )}
      <EventPanel
        events={run.events}
        state={run.state}
        error={run.error}
        pendingAck={run.pendingAck}
      />
      {prompt && !problem && (
        <SendDialog
          request={request}
          variables={variables}
          names={names}
          send={submit}
          close={() => setPrompt(false)}
        />
      )}
    </div>
  );
}
