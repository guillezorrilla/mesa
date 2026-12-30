import type { ApiPair, ApiProtocol, ApiRequest } from '@mesa/core/browser';
import { SendHorizontal, Square } from 'lucide-react';
import { useId, useState } from 'react';
import { TabLine } from '@/components/controls/TabLine';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { usePlace } from '@/lib/place/usePlace';
import { AuthorizationPanel } from '../editor/AuthorizationPanel';
import { PairTable } from '../editor/PairTable';
import { missingNames, SendDialog } from '../editor/SendDialog';
import { UrlField } from '../editor/UrlField';
import { EventPanel } from './EventPanel';
import { SchemaPanel } from './SchemaPanel';
import { useProtocol } from './useProtocol';

const envelope = `<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/">
  <s:Body>
  </s:Body>
</s:Envelope>`;

export function ProtocolPanel({
  request,
  client,
  variables,
  onChange,
}: {
  request: ApiRequest;
  client: ApiProtocol;
  variables: ApiPair[];
  onChange: (request: ApiRequest) => void;
}) {
  const id = useId();
  const run = useProtocol();
  const remote = usePlace().machine;
  const [tab, setTab] = useState('request');
  const [prompt, setPrompt] = useState(false);
  const streaming = client.kind === 'SSE';
  const busy = run.state === 'Running';
  const names = missingNames(request, variables);
  const submit = (extra: ApiPair[] = []) => void run.send(request, [...variables, ...extra]);
  const update = (next: ApiProtocol) => onChange({ ...request, client: next });
  const headers = (headers: ApiPair[]) => onChange({ ...request, headers });
  const last = run.events.at(-1);
  const tabs: [string, string][] = [
    ['request', streaming ? 'Stream' : client.kind === 'SOAP' ? 'Envelope' : 'Operation'],
  ];
  if (client.kind === 'GraphQL') tabs.push(['schema', 'Schema']);
  tabs.push(['auth', 'Authorization'], ['headers', 'Headers']);

  if (remote)
    return (
      <ErrorLine className="px-5">
        Open API Studio on This Mac to use local protocol clients.
      </ErrorLine>
    );
  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-auto">
      <div className="flex shrink-0 gap-2 px-5 pb-2">
        <div
          inert={busy}
          className="flex min-w-0 flex-1 items-center rounded-lg border border-input focus-within:border-state-working"
        >
          <span className="px-3 font-medium">{client.kind}</span>
          <UrlField
            url={request.url}
            variables={variables}
            onChange={(url) => onChange({ ...request, url })}
          />
        </div>
        {busy ? (
          <Button variant="outline" size="lg" onClick={run.cancel}>
            <Square />
            {streaming ? 'Disconnect' : 'Cancel'}
          </Button>
        ) : (
          <Button
            size="lg"
            disabled={!request.url.trim()}
            onClick={() => (names.length ? setPrompt(true) : submit())}
          >
            <SendHorizontal />
            {streaming ? 'Connect' : 'Send'}
          </Button>
        )}
      </div>
      <div className="px-5 pb-2 text-xs text-muted-foreground">
        Loopback IPs only on this Mac. No redirects. Timeout {request.settings.timeoutMs / 1000} s.
      </div>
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
        className="min-h-44 flex-1 space-y-3 overflow-auto px-5 py-3 text-[13px]"
      >
        {tab === 'auth' && <AuthorizationPanel headers={request.headers} onChange={headers} />}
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
                  variables: JSON.stringify(query.variables, null, 2),
                },
              });
              setTab('request');
            }}
          />
        )}
        {tab === 'request' && (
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
            {!streaming && (
              <label htmlFor={`${id}-request-body`} className="grid gap-1">
                {client.kind === 'SOAP' ? 'SOAP 1.1 envelope' : 'GraphQL operation'}
                <Textarea
                  className="min-h-28 font-mono"
                  spellCheck={false}
                  id={`${id}-request-body`}
                  aria-label="Request body"
                  placeholder={
                    client.kind === 'SOAP' ? envelope : 'Write a query or insert one from Schema'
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
        )}
      </div>
      <EventPanel events={run.events} state={run.state} error={run.error} />
      {prompt && (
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
