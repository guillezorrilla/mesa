import { PageHeader } from '@/components/layout/PageHeader';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';
import { AutomationRulesPanel } from './rules/AutomationRulesPanel';
import { AutomationRunsPanel } from './runs/AutomationRunsPanel';
import { useAutomations } from './useAutomations';

/** Profile rules, explicit installation, approvals and run history. */
export function AutomationsScreen() {
  const automations = useAutomations();
  const { scheduler, refresh } = automations;
  // A run moves on its own (a tick queues it, starts it, ends it), so its row follows while shown.
  useSessionEvents(refresh);
  const run = useRun();
  const { act, acting } = useAct();
  return (
    <section data-testid="automations-screen" className="max-w-3xl space-y-6">
      <PageHeader
        title="Automations"
        description="Optional profile rules. They run once the scheduler is installed."
      />
      <AutomationRulesPanel automations={automations} />
      {scheduler.error && (
        <p role="alert" className="text-destructive">
          {scheduler.error.message}
        </p>
      )}
      {scheduler.data && (
        <>
          <AutomationRunsPanel
            runs={scheduler.data.runs}
            acting={acting}
            onAction={(action, id) =>
              void act(async () => {
                if (
                  await run(action === 'approve' ? 'automations.approve' : 'automations.cancel', {
                    id,
                  })
                )
                  refresh();
                return undefined;
              })
            }
          />
          <div className="flex items-center gap-1 border-t pt-3">
            <Muted role="status" size="xs" className="mr-auto">
              Scheduler {scheduler.data.loaded ? 'loaded' : 'not loaded'}
              {scheduler.data.worker ? ', running' : ''}.
            </Muted>
            {scheduler.data.installed && (
              <Button
                size="xs"
                variant="ghost"
                disabled={acting}
                onClick={() =>
                  void act(async () => {
                    if (await run('automations.uninstall')) refresh();
                    return undefined;
                  })
                }
              >
                Uninstall scheduler
              </Button>
            )}
            <Button size="xs" variant="ghost" onClick={refresh}>
              Refresh status
            </Button>
          </div>
        </>
      )}
    </section>
  );
}
