import type {
  ApiAuthorization,
  ApiPair,
  ApiRequest,
  ApiResponse,
  ApiSettings,
} from '@mesa/core/browser';
import { Circle, CodeXml, SendHorizontal } from 'lucide-react';
import { useRef, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { TabLine } from '@/components/controls/TabLine';
import { Spinner } from '@/components/status/Spinner';
import { Button } from '@/components/ui/button';
import { AuthorizationPanel } from './AuthorizationPanel';
import { BodyPanel } from './body/BodyPanel';
import { bodyProblem } from './body/bodyDraft';
import { useUploads } from './body/useUploads';
import { contractOf, type Source } from './checks/useChecks';
import type { Repository } from './checks/useRepositoryTests';
import { DescriptionField } from './DescriptionField';
import { MethodMenu } from './MethodMenu';
import { PairsPanel, type Presets } from './pairs/PairsPanel';
import { queryParams, withUrl } from './queryParams';
import { ResponsePanel } from './ResponsePanel';
import type { Exchanges } from './response/useExchanges';
import { SendDialog } from './SendDialog';
import { SettingsPanel } from './SettingsPanel';
import { SnippetPanel } from './SnippetPanel';
import { sendDetails } from './send/sendDetails';
import { TestsPanel } from './TestsPanel';
import { UrlField } from './UrlField';
import type { VariableScope } from './variables/scope';

export function RequestPanel({
  request,
  variables,
  presets,
  savePreset,
  removePreset,
  scope,
  onChange,
  onSend: submit,
  repository,
  askResponse,
  source,
  exchanges,
  defaults,
  setDefaults,
  authorization,
  busy,
  response,
  error,
}: Presets & {
  request: ApiRequest;
  variables: ApiPair[];
  scope: VariableScope;
  onChange: (request: ApiRequest) => void;
  onSend: Exchanges['send'];
  askResponse?: (kind: 'ask' | 'investigate') => void;
  source?: Source;
  exchanges?: Exchanges;
  defaults?: ApiSettings;
  setDefaults?: (settings: ApiSettings) => void;
  authorization?: ApiAuthorization;
  repository?: Repository;
  busy: boolean;
  response?: ApiResponse;
  error?: string;
}) {
  const [dialog, setDialog] = useState<'send' | 'snippet'>();
  const [expanded, expand] = useState(false);
  const uploads = useUploads(request, scope, onChange);
  const hookProblem =
    request.requiresScript || request.runnerHooks?.blocked
      ? 'This request requires an unsupported script.'
      : request.runnerHooks
        ? 'Use Run collection to apply the imported hooks.'
        : undefined;
  const problem = hookProblem || uploads.problem || bodyProblem(request.bodyDraft);
  const { inherited, names, scheme } = sendDetails(request, variables, authorization);
  const { proxy, privateCa, clientCert, unixSocket, cookies } = request.settings;
  const pinned = exchanges?.entries.find((row) => row.pinned);
  const onSend = () => {
    if (problem) return;
    if (
      uploads.files.length ||
      request.bodyDraft?.mode === 'form-data' ||
      names.length ||
      scheme ||
      request.auth === 'inherit' ||
      proxy ||
      privateCa ||
      clientCert ||
      unixSocket ||
      cookies
    )
      setDialog('send');
    else {
      uploads.clear();
      void submit({ confirmOrigin: () => setDialog('send') });
    }
  };
  const codeButton = useRef<HTMLButtonElement>(null);
  const needsAuth = request.auth === 'blocked' || (request.auth === 'inherit' && !inherited);
  const [tab, setTab] = useState(needsAuth ? 'Authorization' : 'Params');
  const params = queryParams(request).filter((row) => row.enabled).length;
  const headers = request.headers.filter((row) => row.enabled && row.key).length;
  const disabled =
    busy || needsAuth || !!problem || !request.url.trim() || exchanges?.available === false;
  const changeUrl = (url: string) => onChange(withUrl(request, url));
  return (
    <div className="@container flex min-h-0 flex-1 flex-wrap">
      <div
        className={
          expanded
            ? 'flex min-h-0 flex-1 flex-col [&>:not(section)]:hidden'
            : `flex h-full min-h-0 min-w-0 flex-1 flex-col overflow-auto ${dialog === 'snippet' ? '@max-[50rem]:h-[52%] @max-[50rem]:basis-full' : ''}`
        }
      >
        <form
          className="flex shrink-0 gap-2 px-5 pb-2"
          onSubmit={(e) => {
            e.preventDefault();
            if (!disabled) onSend();
          }}
        >
          <div className="flex min-w-0 flex-1 items-center rounded-lg border border-input bg-background focus-within:border-state-working">
            <MethodMenu
              value={request.method}
              onChange={(method) => onChange({ ...request, method })}
            />
            <UrlField scope={scope} url={request.url} variables={variables} onChange={changeUrl} />
          </div>
          {exchanges?.sending ? (
            <Button
              type="button"
              size="lg"
              disabled={exchanges.stopping}
              onClick={exchanges.cancel}
            >
              <Spinner />
              {exchanges.stopping ? 'Cancelling...' : 'Cancel'}
            </Button>
          ) : (
            <Button
              type="submit"
              size="lg"
              className="h-11 rounded-lg has-[>svg]:px-5"
              disabled={disabled}
              title={needsAuth ? 'Choose authorization before sending.' : problem}
            >
              {busy ? <Spinner /> : <SendHorizontal aria-hidden />} Send
            </Button>
          )}
          <IconButton
            ref={codeButton}
            label="Code snippet"
            active={dialog === 'snippet'}
            icon={CodeXml}
            disabled={!request.url.trim()}
            className="self-center"
            onClick={() => setDialog(dialog === 'snippet' ? undefined : 'snippet')}
          />
        </form>
        {hookProblem && <p className="px-5 text-muted-foreground">{hookProblem}</p>}
        {exchanges?.available === false && (
          <p className="px-5 text-muted-foreground">Send is available on This Mac only.</p>
        )}
        {dialog === 'send' && !problem && (
          <SendDialog
            request={request}
            variables={variables}
            names={names}
            scheme={scheme}
            picks={uploads.picks}
            send={(once, connection) => {
              void submit({
                once,
                connection,
                files: uploads.files.length ? uploads.files : undefined,
              });
              uploads.clear();
            }}
            close={() => setDialog(undefined)}
          />
        )}

        <TabLine
          label="Request"
          look="pill"
          className="shrink-0 overflow-x-auto border-b px-5 py-1 [&_button]:text-[13px]"
          value={tab}
          onChange={setTab}
          tabs={[
            ['Docs', 'Docs'],
            ['Params', params ? `Params ${params}` : 'Params'],
            ['Authorization', 'Authorization'],
            ['Headers', headers ? `Headers ${headers}` : 'Headers'],
            [
              'Body',
              <>
                Body
                {(request.body ||
                  request.bodyDraft?.mode === 'binary' ||
                  request.bodyDraft?.mode === 'form-data') && (
                  <Circle
                    aria-label="Configured"
                    className="ml-2 inline-block size-1.5 fill-current text-state-idle"
                  />
                )}
              </>,
            ],
            ['Tests', request.checks?.length ? `Tests ${request.checks.length}` : 'Tests'],
            ['Settings', 'Settings'],
          ]}
        />
        <div
          key={tab}
          role="tabpanel"
          aria-label={`Request ${tab}`}
          className="min-h-40 flex-1 overflow-auto px-5 py-3 text-[13px]"
        >
          {(tab === 'Params' || tab === 'Headers') && (
            <PairsPanel
              kind={tab === 'Params' ? 'params' : 'headers'}
              request={request}
              onChange={onChange}
              openTab={setTab}
              presets={presets}
              savePreset={savePreset}
              removePreset={removePreset}
              inherited={
                request.auth === 'inherit' && inherited && inherited[1] !== 'none'
                  ? {
                      key: typeof inherited[1] === 'string' ? 'Authorization' : inherited[1].key,
                      source: inherited[0] || scope.collection.name,
                    }
                  : undefined
              }
            />
          )}
          {tab === 'Authorization' && (
            <AuthorizationPanel
              headers={request.headers}
              auth={request.auth}
              inherited={
                inherited
                  ? `Using ${inherited[0] || scope.collection.name}${inherited[1] === 'none' ? ' (No auth)' : ''}`
                  : 'Set authorization on the collection or folder before sending.'
              }
              onChange={(headers, auth) => onChange({ ...request, headers, auth })}
            />
          )}
          {tab === 'Tests' && (
            <TestsPanel
              key={exchanges?.last?.id}
              checks={request.checks ?? []}
              checked={exchanges?.last?.checked}
              stale={exchanges?.stale}
              onRechecked={exchanges?.rechecked}
              contract={source && contractOf(request, source)}
              change={(checks) => onChange({ ...request, checks })}
              repository={exchanges?.sending ? undefined : repository}
              response={busy ? undefined : response}
            />
          )}
          {tab === 'Settings' && (
            <SettingsPanel
              defaults={defaults}
              setDefaults={setDefaults}
              settings={request.settings}
              onChange={(settings) => onChange({ ...request, settings })}
            />
          )}
          {tab === 'Body' && <BodyPanel request={request} uploads={uploads} />}
          {tab === 'Docs' && (
            <>
              <DescriptionField
                value={request.description}
                onChange={(description) => onChange({ ...request, description })}
              />
              <h4 className="my-2 font-medium">Saved examples</h4>
              {pinned && exchanges ? (
                <Button variant="outline" size="sm" onClick={() => exchanges.select(pinned.id)}>
                  {pinned.method} / HTTP {pinned.response?.status} / {pinned.environment}
                </Button>
              ) : (
                <p>Bookmark a response to keep an example until reload.</p>
              )}
            </>
          )}
        </div>
        <ResponsePanel
          expanded={expanded}
          expand={expand}
          exchanges={exchanges}
          ask={askResponse}
          openTab={(next) => {
            expand(false);
            setTab(next);
          }}
          showTests={() => {
            expand(false);
            setTab('Tests');
          }}
          busy={exchanges?.sending ?? busy}
          error={error}
          response={response}
        />
      </div>
      {!expanded && dialog === 'snippet' && (
        <SnippetPanel
          authorization={request.auth === 'inherit' ? authorization : undefined}
          request={request}
          close={() => {
            setDialog(undefined);
            codeButton.current?.focus();
          }}
        />
      )}
    </div>
  );
}
