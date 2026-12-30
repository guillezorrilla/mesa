import type { ApiAutomation, ApiAutomationAction } from '@mesa/core/browser';
import { Pause, Play } from 'lucide-react';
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
  inspect: () => void;
}) {
  const active = monitor.nextAt !== null;
  // A due check starts within a second here, so a longer wait means it could not.
  const now = useNow();
  const overdue = monitor.nextAt !== null && now - monitor.nextAt > 10_000;
  return (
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
      </div>
      <p className="text-muted-foreground">
        {installed === null
          ? 'Cannot read scheduler status. Keep this dialog open for automatic checks.'
          : installed
            ? 'The local scheduler can also run checks while this dialog is closed.'
            : 'Keep this dialog open for automatic checks. The local scheduler is off.'}
        {monitor.nextAt !== null &&
          ` ${overdue ? 'Check overdue since' : 'Next check due'} ${new Date(monitor.nextAt).toLocaleString()}.`}
      </p>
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
      <div className="flex flex-wrap gap-4 border-t pt-3 text-muted-foreground text-xs tabular-nums">
        <span>{monitor.requests} requests</span>
        <span>{monitor.unmatched} unmatched</span>
        <span>{monitor.missed} missed runs</span>
      </div>
      <MonitorHealth monitor={monitor} inspect={inspect} />
    </>
  );
}
