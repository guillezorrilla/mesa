import type { ApiCollection, ApiEnvironment } from '@mesa/core/browser';
import { ChevronDown, ChevronUp, Play } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';
import { Textarea } from '@/components/ui/textarea';
import { usePlace } from '@/lib/place/usePlace';
import { methodColor } from '../editor/methodColor';
import { RunReportPanel } from './RunReportPanel';
import { useCollectionRun } from './useCollectionRun';

const unsupported = {
  script: 'Scripts are unsupported',
  package: 'A required package is unavailable',
  completion: 'Unsupported callback or delay over 1 second',
  visualizer: 'Unsupported response template',
};

type Props = { collection: ApiCollection; environment?: ApiEnvironment };

export function CollectionRunner({ disabled, ...props }: Props & { disabled: boolean }) {
  // A library refresh may replace requests or variables under the same IDs during review.
  const [review, setReview] = useState<Props>();
  const { machine, live } = usePlace();
  if (machine !== undefined || !live) return null;
  return (
    <>
      <Button
        size="sm"
        variant="outline"
        disabled={disabled || !props.collection.requests.length}
        onClick={() => setReview(props)}
      >
        <Play />
        Run collection
      </Button>
      {review && <CollectionRunDialog {...review} close={() => setReview(undefined)} />}
    </>
  );
}

function CollectionRunDialog({ collection, environment, close }: Props & { close: () => void }) {
  const s = useCollectionRun(collection, environment);
  const blocked = s.blocked;
  const reason = blocked?.client
    ? `The runner cannot send ${blocked.client.kind} requests`
    : unsupported[blocked?.runnerHooks?.blocked ?? 'script'];
  const description = `${collection.name} on This Mac with ${environment?.name ?? 'no environment'}.`;
  if (s.report)
    return (
      <ActionDialog
        key="report"
        testId="api-run-report"
        size="large"
        title="Run results"
        description={description}
        finished
        aside={
          <Button variant="outline" onClick={s.back}>
            Edit run
          </Button>
        }
        submit={{ label: 'Close', testId: 'api-run-close', disabled: false }}
        onCancel={close}
      >
        <RunReportPanel report={s.report} collection={collection} />
      </ActionDialog>
    );
  return (
    <ActionDialog
      key={s.running ? 'running' : 'configure'}
      testId="api-run"
      size="large"
      title="Run collection"
      description={description}
      setup
      kept={s.running}
      error={
        blocked
          ? `${reason} at ${[collection.name, blocked.folder, blocked.name].filter(Boolean).join('/')}. No requests sent.`
          : s.error
      }
      cancel={s.running ? 'Cancel run' : 'Cancel'}
      onCancel={s.running ? s.cancel : close}
      submit={{
        label: s.running ? (s.stopping ? 'Cancelling...' : 'Running...') : 'Send requests',
        testId: 'api-run-submit',
        disabled: s.running || !!blocked || !s.selected.length,
      }}
      onSubmit={s.run}
    >
      <fieldset disabled={s.running} inert={s.running} className="grid min-w-0 gap-4 text-sm">
        <div className="flex flex-wrap items-end gap-3">
          <label htmlFor="api-run-scope" className="grid min-w-36 flex-1 gap-1">
            Run scope
            <NativeSelect
              id="api-run-scope"
              aria-label="Run scope"
              value={s.folder}
              onChange={(e) => s.setFolder(e.target.value)}
            >
              <option value="">Entire collection</option>
              {s.folders.map((path) => (
                <option key={path} value={path}>
                  {path}
                </option>
              ))}
            </NativeSelect>
          </label>
          <label htmlFor="api-run-timeout" className="grid gap-1">
            Run timeout (ms)
            <Input
              id="api-run-timeout"
              type="number"
              required
              min={1}
              max={300000}
              value={s.timeout}
              onChange={(e) => s.setTimeoutMs(e.target.value)}
            />
          </label>
          <label htmlFor="api-run-bail" className="flex h-9 items-center gap-2">
            <Checkbox
              id="api-run-bail"
              aria-label="Stop on failure"
              checked={s.bail}
              onCheckedChange={(v) => s.setBail(v === true)}
            />
            Stop on failure
          </label>
        </div>
        <div className="grid gap-2">
          <div className="flex items-center justify-between gap-3">
            <h3 className="font-medium">Request order</h3>
            <span className="text-xs text-muted-foreground">{s.selected.length} per row</span>
          </div>
          <ol className="max-h-52 divide-y overflow-auto rounded-md border bg-background">
            {s.selected.map((request, i) => (
              <li className="flex flex-wrap items-center gap-2 p-2" key={request.id}>
                <span className="w-5 text-center text-xs text-muted-foreground tabular-nums">
                  {i + 1}
                </span>
                <span className={`font-mono text-xs ${methodColor(request.method)}`}>
                  {request.client?.kind ?? request.method}
                </span>
                <span className="min-w-24 flex-1 truncate" title={request.url}>
                  {request.folder && (
                    <span className="text-muted-foreground">{request.folder}/</span>
                  )}
                  {request.name}
                </span>
                <span className="text-muted-foreground text-xs">
                  {request.checks?.length ?? 0} checks
                </span>
                {request.runnerHooks?.output ? (
                  <span className="text-xs">
                    Capture {request.runnerHooks.output.source} as {request.runnerHooks.output.name}
                  </span>
                ) : (
                  <Input
                    className="h-8 w-28 font-mono text-xs"
                    placeholder="/id"
                    aria-label={`Capture JSON path from ${request.name}`}
                    value={Object.hasOwn(s.captures, request.id) ? s.captures[request.id] : ''}
                    onChange={(e) => s.setCaptures({ ...s.captures, [request.id]: e.target.value })}
                  />
                )}
                <IconButton
                  icon={ChevronUp}
                  label={`Move ${request.name} up`}
                  disabled={i === 0}
                  onClick={() => s.move(i, -1)}
                />
                <IconButton
                  icon={ChevronDown}
                  label={`Move ${request.name} down`}
                  disabled={i === s.selected.length - 1}
                  onClick={() => s.move(i, 1)}
                />
                {request.runnerHooks && !request.runnerHooks.blocked && (
                  <span className="basis-full pl-7 text-muted-foreground text-xs">
                    {[
                      request.runnerHooks.input &&
                        `Map column ${request.runnerHooks.input.source} to ${request.runnerHooks.input.name}`,
                      request.runnerHooks.output && 'Use capture in the next request only',
                      request.runnerHooks.waitMs && `Wait ${request.runnerHooks.waitMs} ms`,
                      request.runnerHooks.showStatus && 'Show HTTP status',
                    ]
                      .filter(Boolean)
                      .join(' / ')}
                  </span>
                )}
              </li>
            ))}
          </ol>
          <p className="text-xs text-muted-foreground">
            Enter a JSON path like /id to use its value as {'{{previous}}'} in the next request.
          </p>
        </div>
        <div className="grid gap-2">
          <div className="flex items-center justify-between gap-3">
            <label htmlFor="api-run-data" className="font-medium">
              Dataset (optional)
            </label>
            <div className="w-24">
              <NativeSelect
                aria-label="Dataset format"
                size="sm"
                value={s.format}
                onChange={(e) => s.setFormat(e.target.value === 'csv' ? 'csv' : 'json')}
              >
                <option value="csv">CSV</option>
                <option value="json">JSON</option>
              </NativeSelect>
            </div>
          </div>
          <Textarea
            id="api-run-data"
            rows={4}
            spellCheck={false}
            autoComplete="off"
            className="max-h-44 bg-panel font-mono text-xs"
            value={s.text}
            onChange={(e) => s.setText(e.target.value)}
            placeholder={
              s.format === 'csv' ? 'ship,port\nKelp,West' : '[{"ship":"Kelp","port":"West"}]'
            }
          />
          <p className="text-xs text-muted-foreground">
            Use trusted data. Each row can change the destination URL and overrides matching
            variables for this run only. Leave blank to run once. Maximum 1,000 steps.
          </p>
        </div>
        {s.selected.some((r) => !r.settings.verifyTls) && (
          <ErrorLine>At least one request has TLS verification off.</ErrorLine>
        )}
      </fieldset>
    </ActionDialog>
  );
}
