import { RefreshCw } from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { RetryState } from '@/components/status/RetryState';
import { WorkingState } from '@/components/status/WorkingState';
import {
  DIALOG_WIDTH,
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from '@/components/ui/dialog';
import { useCommand } from '@/lib/calls/useCommand';
import { useReadAt } from '@/lib/time/useReadAt';
import { cn } from '@/lib/utils';
import { PlanLimitsSection } from './limits/PlanLimitsSection';
import { usePlanLimits } from './limits/usePlanLimits';
import { CostAlerts } from './spend/CostAlerts';
import { UsageByAgent } from './spend/UsageByAgent';
import { UsageByDay } from './spend/UsageByDay';
import { type ChartDays, type ChartMode, UsageChart } from './spend/UsageChart';
import { UsageStatCards } from './spend/UsageStatCards';
import { UsageScope } from './UsageScope';
import { WeeklyRewind } from './WeeklyRewind';

/** The Usage & Estimated Costs window, over the same `mesa usage` report as the CLI. */
export function UsageDialog(props: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onSession: (id: string) => void;
}) {
  return (
    <Dialog open={props.open} onOpenChange={props.onOpenChange}>
      <DialogContent
        data-testid="usage-panel"
        className={cn('gap-0 overflow-hidden bg-card p-0', DIALOG_WIDTH.large)}
      >
        <UsageBody onSession={props.onSession} />
      </DialogContent>
    </Dialog>
  );
}

/** Mounted only while the dialog is open, so the report is read when it is shown. */
function UsageBody(props: { onSession: (id: string) => void }) {
  const [session, setSession] = useState('');
  const [days, setDays] = useState<ChartDays>(30);
  const [mode, setMode] = useState<ChartMode>('cost');
  // The sessions of the last all-sessions report, kept while one session's report shows.
  const [kept, setKept] = useState<string[]>([]);
  const usage = useCommand('usage.list', { session: session || undefined });
  const config = useCommand('config.get');
  const limits = usePlanLimits();
  const report = usage.data;
  const updated = useReadAt(report);
  const failed = report ? undefined : usage.error?.message;
  // Both not read for one reason: said once, and Try again reads both.
  const both = failed !== undefined && limits.failed === failed;
  const retained = report && !session ? [...new Set(report.rows.map((row) => row.session))] : kept;
  return (
    <>
      <div className="flex min-h-15 items-center justify-between gap-3 border-b py-3 pr-14 pl-6">
        <DialogTitle className="pr-0">Usage and estimated costs</DialogTitle>
        <span className="flex items-center gap-2">
          <UsageScope
            value={session}
            retained={retained}
            onChange={(next) => {
              setKept(retained);
              setSession(next);
            }}
          />
          <IconButton
            label="Refresh"
            icon={RefreshCw}
            disabled={usage.busy}
            className={usage.busy ? '[&_svg]:animate-spin' : undefined}
            onClick={() => void usage.refresh()}
          />
        </span>
      </div>
      <div className="max-h-[70vh] space-y-4 overflow-y-auto px-6 py-4">
        {!session && !both && <PlanLimitsSection limits={limits} />}
        {!report && (
          <div className="grid min-h-60">
            {failed ? (
              <RetryState
                title="Your usage could not be read"
                message={failed}
                onRetry={() => Promise.all([usage.refresh(), both && limits.reload()])}
              />
            ) : (
              <WorkingState>Reading your usage</WorkingState>
            )}
          </div>
        )}
        {report && (
          <>
            <UsageStatCards report={report} />
            <UsageChart report={report} days={days} mode={mode} onDays={setDays} onMode={setMode} />
            <UsageByAgent breakdown={report.breakdown} agents={report.agents} />
            <UsageByDay daily={report.daily.slice(-days)} />
            {config.data && !session && (
              <CostAlerts
                usage={config.data.usage}
                report={report}
                onSaved={async () => {
                  await Promise.all([config.refresh(), usage.refresh()]);
                }}
              />
            )}
            <WeeklyRewind onSession={props.onSession} />
          </>
        )}
      </div>
      <DialogDescription className="border-t px-4 py-3 text-center text-xs">
        Estimates from public list prices, not billing, read from session records in your profile
        {updated ? `. Updated ${new Date(updated).toLocaleTimeString()}` : ''}
      </DialogDescription>
    </>
  );
}
