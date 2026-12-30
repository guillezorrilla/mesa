import { Monitor, Pause, Play } from 'lucide-react';
import { useState } from 'react';
import { TabLine } from '@/components/controls/TabLine';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Working } from '@/components/status/Working';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { FlowEditorPanel } from './FlowEditorPanel';
import { FlowPanel } from './FlowPanel';
import { MockPanel } from './MockPanel';
import { useAutomation } from './useAutomation';
import { WebhookPanel } from './WebhookPanel';

export function AutomationDialog({ close }: { close: () => void }) {
  const {
    read,
    monitor,
    dirty,
    edit,
    discard,
    values,
    send,
    save,
    check,
    manual,
    error,
    diagnosis,
  } = useAutomation();
  const [tab, setTab] = useState<'Monitor' | 'Mock' | 'Flow' | 'History' | 'Webhook'>('Monitor');
  const frame = {
    testId: 'api-automation',
    size: 'large',
    title: 'Local automation',
    description: 'One monitor for this profile. Each check starts a temporary mock on 127.0.0.1.',
    onCancel: close,
    finished: true,
    setup: true,
    kept: true,
    submit: { label: 'Close', disabled: false, testId: 'close-automation' },
  } as const;
  if (!monitor || !values)
    return (
      <ActionDialog {...frame}>
        {read.error ? (
          <RetryAlert
            title="Cannot read the monitor"
            message={read.error.message}
            onRetry={read.refresh}
          />
        ) : (
          <Working>Reading monitor</Working>
        )}
      </ActionDialog>
    );
  const pending = check.pending;
  const installed = read.data?.installed;
  const active = monitor.nextAt !== null;
  const latest = monitor.history[0];
  return (
    <ActionDialog
      {...frame}
      error={error || read.error?.message}
      dirty={dirty}
      note={
        <>
          <Monitor className="size-4" />
          This Mac
        </>
      }
    >
      <div className="grid min-w-0 gap-4 bg-background text-sm **:disabled:cursor-not-allowed **:focus-visible:transition-none **:data-[slot=button]:transition-colors">
        <TabLine
          label="Local automation"
          tabs={[
            ['Monitor', 'Monitor'],
            ['Mock', 'Mock'],
            ['Flow', 'Flow'],
            ['History', 'History'],
            ['Webhook', 'Webhook'],
          ]}
          value={tab}
          onChange={setTab}
          className="gap-1 overflow-x-auto border-b *:px-2 *:py-2 *:focus-visible:ring-inset *:active:bg-accent"
        />
        {tab === 'Monitor' && (
          <>
            <div className="flex flex-wrap items-center gap-2">
              <strong className="mr-auto font-medium">
                {active ? 'Active' : 'Paused'} / Every {monitor.seconds}s
              </strong>
              {active && (
                <Button
                  variant="outline"
                  size="sm"
                  disabled={pending || dirty}
                  onClick={() => send({ action: 'run', runId: crypto.randomUUID() })}
                >
                  <Play />
                  Run now
                </Button>
              )}
              <Button
                size="sm"
                disabled={pending || (!active && dirty)}
                onClick={() =>
                  send(
                    active ? { action: 'pause' } : { action: 'resume', runId: crypto.randomUUID() },
                  )
                }
              >
                {active ? (
                  <>
                    <Pause />
                    Pause
                  </>
                ) : (
                  <>
                    <Play />
                    {latest ? 'Resume' : 'Start monitor'}
                  </>
                )}
              </Button>
            </div>
            <p className="text-muted-foreground">
              {installed === null
                ? 'Cannot read scheduler status. Keep this dialog open for automatic checks.'
                : installed
                  ? 'The local scheduler can also run checks while this dialog is closed.'
                  : 'Keep this dialog open for automatic checks. The local scheduler is off.'}
              {monitor.nextAt !== null &&
                ` Next check due ${new Date(monitor.nextAt).toLocaleString()}.`}
            </p>
            <div className="grid grid-cols-2 gap-3">
              <Label className="grid gap-1">
                Interval in seconds
                <Input
                  disabled={pending}
                  type="number"
                  min={30}
                  max={86400}
                  value={values.seconds}
                  onChange={(e) => edit({ ...values, seconds: e.target.value })}
                />
              </Label>
              <Label className="grid gap-1">
                Retries
                <NativeSelect
                  disabled={pending}
                  value={values.retries}
                  onChange={(e) => edit({ ...values, retries: Number(e.target.value) })}
                >
                  {[0, 1, 2].map((n) => (
                    <option key={n} value={n}>
                      {n}
                    </option>
                  ))}
                </NativeSelect>
              </Label>
            </div>
            <div className="flex flex-wrap gap-4 border-t pt-3 text-muted-foreground text-xs tabular-nums">
              <span>{monitor.requests} requests</span>
              <span>{monitor.unmatched} unmatched</span>
              <span>{monitor.missed} missed runs</span>
            </div>
            {latest && (
              <div
                role="status"
                className="flex items-center gap-3 rounded-md border bg-panel px-3 py-2"
              >
                <strong
                  className={
                    latest.cancelled
                      ? 'text-muted-foreground'
                      : latest.passed
                        ? 'text-state-idle'
                        : 'text-state-failed'
                  }
                >
                  {latest.cancelled ? 'Cancelled' : latest.passed ? 'Passed' : 'Failed'}
                </strong>
                <span>GET {latest.route}</span>
                <Button
                  className="ml-auto"
                  size="sm"
                  variant="ghost"
                  onClick={() => setTab('History')}
                >
                  Inspect flow
                </Button>
              </div>
            )}
          </>
        )}
        {tab === 'Mock' && <MockPanel values={values} edit={edit} pending={pending} />}
        {tab === 'Flow' && (
          <FlowEditorPanel
            route={values.route}
            flow={values.flow}
            disabled={pending}
            edit={(flow) => edit({ ...values, flow })}
          />
        )}
        {tab === 'History' && (
          <FlowPanel
            history={monitor.history}
            diagnosis={diagnosis}
            pending={manual.pending}
            send={send}
          />
        )}
        {tab === 'Webhook' && read.data && (
          <WebhookPanel data={read.data} send={send} pending={manual.pending} />
        )}
        {dirty && (
          <div className="flex gap-2">
            <Button size="sm" disabled={pending} onClick={save}>
              Save settings
            </Button>
            <Button size="sm" variant="ghost" disabled={pending} onClick={discard}>
              Discard
            </Button>
          </div>
        )}
        {[check, manual].map((operation) => {
          const { pending, task, stopping, cancel } = operation;
          return (
            pending && (
              <div
                key={operation === check ? 'monitor' : 'manual'}
                className="flex items-center justify-between gap-2"
              >
                <Working>
                  {task === 'capture'
                    ? 'Waiting for a webhook...'
                    : task === 'diagnose'
                      ? 'Asking agent...'
                      : 'Updating local automation...'}
                </Working>
                {task && (
                  <Button size="sm" variant="outline" disabled={stopping} onClick={cancel}>
                    {stopping
                      ? 'Cancelling...'
                      : task === 'capture'
                        ? 'Cancel capture'
                        : task === 'diagnose'
                          ? 'Cancel task'
                          : 'Cancel run'}
                  </Button>
                )}
              </div>
            )
          );
        })}
      </div>
    </ActionDialog>
  );
}
