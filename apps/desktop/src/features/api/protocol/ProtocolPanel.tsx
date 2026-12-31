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
import { usePlace } from '@/lib/place/usePlace';
import { AuthorizationPanel } from '../editor/AuthorizationPanel';
import { DescriptionField } from '../editor/DescriptionField';
import { PairTable } from '../editor/PairTable';
import { SendDialog } from '../editor/SendDialog';
import { sendDetails } from '../editor/send/sendDetails';
import { useTypedAuth } from '../editor/send/useTypedAuth';
import type { TypedStore } from '../editor/send/useTypedStore';
import { UrlField } from '../editor/UrlField';
import { VariableFields } from '../editor/variables/VariableFields';
import type { Offer } from './Catalog';
import {
  acceptsMessages,
  addressHint,
  canDescribe,
  isProgram,
  signsIn,
  tableQuery,
} from './client';
import { EventPanel } from './EventPanel';
import { ProtocolFields } from './fields/ProtocolFields';
import { LiveMessage } from './LiveMessage';
import { LoginSection } from './LoginSection';
import { ProtocolSettings } from './ProtocolSettings';
import { SchemaPanel } from './SchemaPanel';
import { type Purpose, useProtocol } from './useProtocol';

export function ProtocolPanel({
  request,
  collection,
  client,
  variables,
  typedStore,
  onChange,
}: {
  request: ApiRequest;
  collection: ApiCollection;
  client: ApiProtocol;
  variables: ApiPair[];
  typedStore: TypedStore;
  onChange: (request: ApiRequest) => void;
}) {
  const remote = usePlace().machine;
  const [tab, setTab] = useState('request');
  const [prompt, setPrompt] = useState<Purpose>();
  const run = useProtocol(setPrompt);
  const socket = acceptsMessages(client);
  const headless = client.kind === 'MQTT' || client.kind === 'Kafka' || client.kind === 'Data';
  const login = signsIn(client, request.url);
  const program = isProgram(client, request.url);
  const streaming = client.kind === 'SSE' || socket;
  const stopping = run.state === 'Stopping';
  const busy = run.state === 'Running' || stopping;
  const outgoing =
    client.kind === 'Kafka' && client.operation === 'Consume' ? { ...request, body: '' } : request;
  const { names, inherited, scheme, secrets } = sendDetails(
    outgoing,
    variables,
    collection.authorization,
  );
  const supported =
    inherited && (typeof inherited[1] !== 'string' || inherited[1] === 'none')
      ? inherited
      : undefined;
  const signed = login && scheme === 'basic';
  const typed = useTypedAuth(typedStore, [request.id], request, variables, {
    scheme: signed ? scheme : undefined,
    secrets,
  });
  const needsAuth =
    (!!scheme && !signed) ||
    request.auth === 'blocked' ||
    (request.auth === 'inherit' && !supported);
  const problem =
    headless && ((request.auth && !signed) || request.headers.some((h) => h.enabled))
      ? 'Remove the headers and choose No auth, or a username and password.'
      : needsAuth
        ? 'Choose a header in Authorization or select No auth.'
        : request.bodyDraft?.mode === 'binary' || request.bodyDraft?.mode === 'form-data'
          ? 'File and multipart bodies require an HTTP request.'
          : request.runnerHooks || request.requiresScript
            ? 'This protocol client cannot run request scripts or hooks.'
            : undefined;
  const submit = (purpose: Purpose, extra: ApiPair[] = [], connection?: ApiConnection) =>
    void run.send(outgoing, variables, extra, collection.authorization, connection, purpose);
  const start = (purpose: Purpose) => {
    if (busy || disabled) return;
    if (names.length || signed || request.settings.privateCa) setPrompt(purpose);
    else submit(purpose);
  };
  const disabled = !!problem || !request.url.trim();
  const update = (next: ApiProtocol) => onChange({ ...request, client: next });
  const headers = (headers: ApiPair[]) => onChange({ ...request, headers });
  const last = run.events.at(-1);
  function use(offer: Offer) {
    if ('schema' in offer && client.kind === 'GraphQL') {
      update({ ...client, schema: offer.schema });
      setTab('schema');
    } else if ('rpc' in offer && client.kind === 'gRPC') {
      onChange({
        ...request,
        client: { ...client, method: offer.rpc.name },
        body: JSON.stringify(offer.rpc.input),
      });
      setTab('request');
    } else if ('table' in offer) {
      onChange({ ...request, body: tableQuery(request.url, offer.table) });
      setTab('request');
    }
  }
  const label = {
    AI: 'Prompt',
    Data: 'Query',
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
  if (!headless || login || request.auth || tab === 'auth') tabs.push(['auth', 'Authorization']);
  if (!headless || request.headers.length || tab === 'headers')
    tabs.push([
      'headers',
      client.kind === 'gRPC' ? 'Metadata' : program ? 'Environment' : 'Headers',
    ]);
  tabs.push(['settings', 'Settings']);

  if (remote)
    return (
      <ErrorLine className="px-5">
        Open API Studio on This Mac to use local protocol clients.
      </ErrorLine>
    );
  return (
    <VariableFields
      variables={variables}
      className="@container/protocol flex min-h-0 min-w-0 flex-1 flex-col overflow-auto"
    >
      <form
        className="flex shrink-0 flex-col gap-2 px-5 pb-2 @sm/protocol:flex-row"
        onSubmit={(e) => {
          e.preventDefault();
          start('send');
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
        {canDescribe(client) && !busy && (
          <Button
            type="button"
            variant="outline"
            size="lg"
            className="h-11 rounded-lg"
            disabled={disabled}
            onClick={() => start('describe')}
          >
            {client.kind === 'Data'
              ? 'List tables'
              : client.kind === 'gRPC'
                ? 'List methods'
                : 'Read schema'}
          </Button>
        )}
      </form>
      <div className="px-5 pb-2 text-xs text-muted-foreground">
        {addressHint(client)} Another machine is confirmed before each send. Timeout{' '}
        {request.settings.timeoutMs / 1000} s.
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
        {tab === 'auth' && headless && (
          <LoginSection
            auth={request.auth}
            typed={typed}
            onChange={(auth) => onChange({ ...request, headers: [], auth })}
          />
        )}
        {tab === 'auth' && !headless && (
          <AuthorizationPanel
            headersOnly
            typed={typed}
            rule={supported?.[1]}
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
          <ProtocolSettings
            settings={request.settings}
            program={program}
            streaming={streaming}
            onChange={(settings) => onChange({ ...request, settings })}
          />
        )}
        {tab === 'request' && (
          <ProtocolFields client={client} request={request} onChange={onChange} last={last} />
        )}
      </div>
      {socket && run.state === 'Running' && run.connected && (
        <LiveMessage
          binary={client.kind === 'WebSocket' && !!client.binary}
          pending={run.pendingAck}
          send={run.message}
        />
      )}
      <EventPanel
        events={run.events}
        state={run.state}
        error={run.error}
        pendingAck={run.pendingAck}
        use={use}
      />
      {prompt && !problem && (
        <SendDialog
          request={request}
          variables={variables}
          names={names}
          scheme={signed ? scheme : undefined}
          typed={typed}
          send={(extra, connection) => submit(prompt, extra, connection)}
          close={() => setPrompt(undefined)}
        />
      )}
    </VariableFields>
  );
}
