import type { ApiPair, ApiRequest, ApiResponse } from '@mesa/core/browser';
import { CodeXml, SendHorizontal } from 'lucide-react';
import { useId, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { TabLine } from '@/components/controls/TabLine';
import { Spinner } from '@/components/status/Spinner';
import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { cn } from '@/lib/utils';
import { AuthorizationPanel } from './AuthorizationPanel';
import { methodColor, methods } from './methodColor';
import { PairTable } from './PairTable';
import { queryParams } from './queryParams';
import { ResponsePanel } from './ResponsePanel';
import { missingNames, SendDialog } from './SendDialog';
import { SettingsPanel } from './SettingsPanel';
import { SnippetDialog } from './SnippetDialog';
import { TestsPanel } from './TestsPanel';
import { UrlField } from './UrlField';

export function RequestPanel({
  request,
  variables,
  onChange,
  onSend: submit,
  askTests,
  busy,
  response,
  error,
}: {
  request: ApiRequest;
  variables: ApiPair[];
  onChange: (request: ApiRequest) => void;
  onSend: (extra?: ApiPair[]) => void;
  askTests: () => void;
  busy: boolean;
  response?: ApiResponse;
  error?: string;
}) {
  const [dialog, setDialog] = useState<'send' | 'snippet'>();
  const names = missingNames(request, variables);
  const onSend = () => {
    if (names.length) setDialog('send');
    else submit();
  };
  const fieldId = useId();
  const [tab, setTab] = useState('Params');
  const params = queryParams(request.url);
  const headers = request.headers.filter((row) => row.enabled && row.key).length;
  const disabled = busy || !request.url.trim();
  const changeUrl = (url: string) => onChange({ ...request, url });
  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-auto">
      <form
        className="flex shrink-0 gap-2 px-5 pb-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (!disabled) onSend();
        }}
      >
        <div className="flex min-w-0 flex-1 items-center rounded-lg border border-input bg-card focus-within:border-state-working">
          <div className="w-28 shrink-0">
            <NativeSelect
              aria-label="HTTP method"
              className={cn(
                'h-10 truncate border-none font-semibold shadow-none dark:bg-transparent',
                methodColor(request.method),
              )}
              value={request.method}
              onChange={(e) => onChange({ ...request, method: e.target.value })}
            >
              {[...new Set([...methods, request.method])].map((method) => (
                <option key={method}>{method}</option>
              ))}
            </NativeSelect>
          </div>
          <UrlField url={request.url} variables={variables} onChange={changeUrl} />
        </div>
        <Button
          type="submit"
          size="lg"
          className="h-11 rounded-lg has-[>svg]:px-5"
          disabled={disabled}
        >
          {busy ? <Spinner /> : <SendHorizontal aria-hidden />} Send
        </Button>
        <IconButton
          label="Export cURL"
          icon={CodeXml}
          disabled={!request.url.trim()}
          className="self-center"
          onClick={() => setDialog('snippet')}
        />
      </form>
      {dialog === 'send' && (
        <SendDialog
          request={request}
          variables={variables}
          names={names}
          send={submit}
          close={() => setDialog(undefined)}
        />
      )}
      {dialog === 'snippet' && (
        <SnippetDialog request={request} variables={variables} close={() => setDialog(undefined)} />
      )}
      <TabLine
        label="Request"
        look="pill"
        className="shrink-0 overflow-x-auto border-b px-5 py-1 [&_button]:text-[13px]"
        value={tab}
        onChange={setTab}
        tabs={[
          ['Params', params.rows.length ? `Params ${params.rows.length}` : 'Params'],
          ['Authorization', 'Authorization'],
          ['Headers', headers ? `Headers ${headers}` : 'Headers'],
          ['Body', 'Body'],
          ['Tests', request.checks?.length ? `Tests ${request.checks.length}` : 'Tests'],
          ['Settings', 'Settings'],
          ['Docs', 'Docs'],
        ]}
      />
      <div
        key={tab}
        role="tabpanel"
        aria-label={`Request ${tab}`}
        className="min-h-40 flex-1 overflow-auto px-5 py-3 text-[13px]"
      >
        {tab === 'Params' && (
          <>
            <h3 className="mb-3 font-medium">Query params</h3>
            <PairTable
              query
              rows={params.rows}
              onChange={(next) => changeUrl(params.replace(next))}
            />
          </>
        )}
        {tab === 'Headers' && (
          <>
            <h3 className="mb-3 font-medium">Request headers</h3>
            <PairTable
              rows={request.headers}
              onChange={(headers) => onChange({ ...request, headers })}
            />
          </>
        )}
        {tab === 'Authorization' && (
          <AuthorizationPanel
            headers={request.headers}
            onChange={(headers) => onChange({ ...request, headers })}
          />
        )}
        {tab === 'Tests' && (
          <TestsPanel
            checks={request.checks ?? []}
            change={(checks) => onChange({ ...request, checks })}
            ask={askTests}
            response={response}
          />
        )}
        {tab === 'Settings' && (
          <SettingsPanel
            settings={request.settings}
            onChange={(settings) => onChange({ ...request, settings })}
          />
        )}
        {tab === 'Body' && (
          <label htmlFor={fieldId} className="flex h-full flex-col gap-2">
            Raw body
            <Textarea
              id={fieldId}
              className="min-h-24 flex-1 resize-none font-mono"
              value={request.body}
              spellCheck={false}
              placeholder="Enter the request body"
              onChange={(e) => onChange({ ...request, body: e.target.value })}
            />
          </label>
        )}
        {tab === 'Docs' && (
          <label htmlFor={fieldId} className="flex h-full flex-col gap-2">
            Request description
            <Textarea
              id={fieldId}
              className="min-h-24 flex-1 resize-none"
              value={request.description}
              placeholder="Describe this request"
              onChange={(e) => onChange({ ...request, description: e.target.value })}
            />
          </label>
        )}
      </div>
      <ResponsePanel
        showTests={() => setTab('Tests')}
        busy={busy}
        error={error}
        response={response}
        onRetry={onSend}
      />
    </div>
  );
}
