import type { ApiAutomation } from '@mesa/core/browser';
import { Button } from '@/components/ui/button';
import { missedLine } from './missed';

const at = (time: number) => new Date(time).toLocaleString();

/** How the latest run went, since when the monitor fails or passes again, and what was missed. */
export function MonitorHealth({
  monitor,
  inspect,
}: {
  monitor: ApiAutomation['monitor'];
  inspect: () => void;
}) {
  const { history, lastCompletedPassed: healthy } = monitor;
  const latest = history[0];
  const change = history.find((run) => run.transition);
  const gap = monitor.gap ?? history.find((run) => run.gap)?.gap;
  return (
    <>
      {latest && (
        <div
          role="status"
          className="flex flex-wrap items-center gap-x-3 gap-y-1 rounded-md border bg-panel px-3 py-2"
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
          {change?.transition === 'failed' && healthy === false && (
            <span className="text-muted-foreground">Failing since {at(change.at)}</span>
          )}
          {change?.transition === 'recovered' && healthy && (
            <span className="text-muted-foreground">Recovered {at(change.at)}</span>
          )}
          <Button className="ml-auto" size="sm" variant="ghost" onClick={inspect}>
            Inspect flow
          </Button>
        </div>
      )}
      {gap && <p className="text-muted-foreground">{missedLine(gap)}</p>}
    </>
  );
}
