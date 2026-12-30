import { Monitor } from 'lucide-react';
import { useState } from 'react';
import { TabLine } from '@/components/controls/TabLine';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Working } from '@/components/status/Working';
import { Button } from '@/components/ui/button';
import { FlowEditorPanel } from './FlowEditorPanel';
import { FlowPanel } from './FlowPanel';
import { MockPanel } from './MockPanel';
import { MonitorPanel } from './MonitorPanel';
import { useAutomation } from './useAutomation';
import { WebhookPanel } from './WebhookPanel';

export function AutomationDialog({ close }: { close: () => void }) {
  const { read, monitor, dirty, edit, discard, values, send, save, check, manual, error } =
    useAutomation();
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
          <MonitorPanel
            monitor={monitor}
            installed={read.data?.installed}
            values={values}
            edit={edit}
            dirty={dirty}
            pending={pending}
            pausable={!pending || (!!check.task && !check.stopping)}
            send={send}
            inspect={() => setTab('History')}
          />
        )}
        {tab === 'Mock' && (
          <MockPanel values={values} edit={edit} history={monitor.history} pending={pending} />
        )}
        {tab === 'Flow' && (
          <FlowEditorPanel
            route={values.route}
            flow={values.flow}
            disabled={pending}
            edit={(flow) => edit({ ...values, flow })}
            steps={values.steps}
            editSteps={(steps) => edit({ ...values, steps })}
          />
        )}
        {tab === 'History' && (
          <FlowPanel
            history={monitor.history}
            busy={pending}
            pending={manual.pending}
            send={send}
            open={setTab}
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
