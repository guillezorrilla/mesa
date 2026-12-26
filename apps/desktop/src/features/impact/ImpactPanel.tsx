import { Sparkles } from 'lucide-react';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryState } from '@/components/status/RetryState';
import { WorkingState } from '@/components/status/WorkingState';
import { Button } from '@/components/ui/button';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { ImpactSessionCard } from './ImpactSessionCard';

const PERIODS = [
  [7, 'Last 7 days'],
  [30, 'Last 30 days'],
] as const;

/**
 * Impact's body (CONTEXT.md): its period and scope, the one-sentence summary, and one card per
 * session. Given a project, it opens scoped to it with a switch to the whole profile; given a
 * session, that session's card comes first and open.
 */
export function ImpactPanel(props: {
  project?: string;
  session?: string;
  onSession?: (id: string) => void;
}) {
  const [days, setDays] = useState<7 | 30>(7);
  const [scope, setScope] = useState<'profile' | 'project'>(props.project ? 'project' : 'profile');
  const project = scope === 'project' ? props.project : undefined;
  const report = useCommand('impact.report', { days, ...(project ? { project } : {}) });
  const run = useRun();
  /** Marks a Moment not right, or clears it, then reads the report again to show it. */
  const mark = async (moment: string, undo: boolean) => {
    if (await run('impact.mark', { moment, undo })) await report.refresh();
  };
  const sessions = [...(report.data?.sessions ?? [])].sort(
    (a, b) => Number(b.id === props.session) - Number(a.id === props.session),
  );
  return (
    <div className="min-w-0 space-y-4">
      <div className="flex flex-wrap items-center justify-end gap-2">
        {props.project && (
          <SegmentedControl
            label="Scope"
            options={[
              ['profile', 'Profile'],
              ['project', `Project: ${props.project}`],
            ]}
            value={scope}
            onChange={setScope}
          />
        )}
        <SegmentedControl label="Period" options={PERIODS} value={days} onChange={setDays} />
      </div>
      {!report.data ? (
        <div className="grid min-h-[50vh]">
          {report.error ? (
            <RetryState
              title="Impact could not be read"
              message={report.error.message}
              onRetry={report.refresh}
            />
          ) : (
            <WorkingState>Reading what Mesa did</WorkingState>
          )}
        </div>
      ) : sessions.length === 0 ? (
        <div className="grid min-h-[50vh]">
          <CenteredState
            icon={Sparkles}
            title="No moments yet"
            message={<span data-testid="impact-summary">{report.data.sentence}</span>}
            action={
              days === 7 && (
                <Button size="sm" variant="outline" onClick={() => setDays(30)}>
                  Show the last 30 days
                </Button>
              )
            }
          />
        </div>
      ) : (
        <p data-testid="impact-summary" className="max-w-3xl text-lg leading-relaxed">
          {report.data.sentence}
        </p>
      )}
      <div className="grid gap-3">
        {sessions.map((s) => (
          <ImpactSessionCard
            key={`${s.id}-${days}-${project}`}
            session={s}
            expanded={s.id === props.session}
            onSession={props.onSession}
            onMark={mark}
          />
        ))}
      </div>
    </div>
  );
}
