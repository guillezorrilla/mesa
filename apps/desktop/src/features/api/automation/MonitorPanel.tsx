import type { ApiAutomation, ApiAutomationAction } from '@mesa/core/browser';
import { Activity, Pause, Play } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { NativeSelect } from '@/components/ui/native-select';
import { useNow } from '@/lib/time/useNow';
import type { AutomationDraft } from './draft';
import { MonitorHealth } from './MonitorHealth';

/** The schedule, its limits and usage, and how the latest run went. */
export function MonitorPanel({
  monitor,
  installed,
  values,
  edit,
  dirty,
  pending,
  pausable,
  send,
  configure,
  inspect,
}: {
  monitor: ApiAutomation['monitor'];
  installed: boolean | null | undefined;
  values: AutomationDraft;
  edit: (values: AutomationDraft) => void;
  dirty: boolean;
  pending: boolean;
  /** Pause also stops a check that runs, but waits for a save. */
  pausable: boolean;
  send: (action: ApiAutomationAction) => void;
  configure: () => void;
  inspect: () => void;
}) {
  const active = monitor.nextAt !== null;
  // A due check starts within a second here, so a longer wait means it could not.
  const now = useNow();
  const overdue = monitor.nextAt !== null && now - monitor.nextAt > 10_000;
  return (
    <>
      <section
        aria-label="Monitor status"
        className="flex flex-wrap items-center gap-3 rounded-lg border bg-panel p-4"
      >
        <div className="grid min-w-0 flex-1 basis-64 gap-1">
          <div className="flex flex-wrap items-center gap-2">
            <Activity
              aria-hidden
              className={active ? 'size-4 text-state-idle' : 'size-4 text-muted-foreground'}
            />
            <strong className="font-semibold">
              {active ? 'Monitor active' : 'Monitor paused'}
            </strong>
            <span className="text-xs text-muted-foreground">Every {monitor.seconds}s</span>
          </div>
          <p className="text-sm text-muted-foreground">
            {installed === null
              ? 'Scheduler status unknown. Keep this dialog open for checks.'
              : installed
                ? 'The local scheduler can run checks after you close this dialog.'
                : 'The scheduler is off. Keep this dialog open to run checks.'}
          </p>
          {monitor.nextAt !== null && (
            <p className="text-xs text-muted-foreground">
              {overdue ? 'Check overdue since' : 'Next check due'}{' '}
              {new Date(monitor.nextAt).toLocaleString()}
            </p>
          )}
        </div>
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
          disabled={active ? !pausable : pending || dirty}
          onClick={() =>
            send(active ? { action: 'pause' } : { action: 'resume', runId: crypto.randomUUID() })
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
              {monitor.history[0] || monitor.lastCompletedPassed != null
                ? 'Resume'
                : 'Start monitor'}
            </>
          )}
        </Button>
      </section>
      <div className="flex flex-wrap items-center gap-2">
        <span className="text-muted-foreground">Monitor request</span>
        <code className="font-medium">GET {monitor.route}</code>
        {monitor.route !== monitor.flow.endpoint && (
          <span className="text-state-waiting">No matching mock route</span>
        )}
        <Button className="ml-auto" size="sm" variant="outline" onClick={configure}>
          Edit mock
        </Button>
      </div>
      <div className="grid gap-3 sm:grid-cols-3">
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
        <Label className="grid gap-1">
          Runs to keep
          <NativeSelect
            disabled={pending}
            value={values.keepRuns}
            onChange={(e) => edit({ ...values, keepRuns: Number(e.target.value) })}
          >
            {[...new Set([10, 25, 50, values.keepRuns])].map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </NativeSelect>
        </Label>
      </div>
      {monitor.requests || monitor.unmatched || monitor.missed ? (
        <div className="flex flex-wrap gap-x-5 gap-y-1 border-t pt-3 text-muted-foreground text-[13px] tabular-nums">
          <span>{monitor.requests} requests</span>
          <span>{monitor.unmatched} unmatched</span>
          <span>{monitor.missed} missed runs</span>
        </div>
      ) : (
        !monitor.history.length &&
        monitor.lastCompletedPassed == null && (
          <p className="border-t pt-3 text-muted-foreground">
            {active ? 'Waiting for the first check.' : 'Start the monitor to run your first check.'}{' '}
            Results appear in History.
          </p>
        )
      )}
      <MonitorHealth monitor={monitor} inspect={inspect} />
    </>
  );
}
