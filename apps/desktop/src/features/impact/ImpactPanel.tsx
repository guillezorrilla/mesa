import { Sparkles } from 'lucide-react';
import { useState } from 'react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryState } from '@/components/status/RetryState';
import { WorkingState } from '@/components/status/WorkingState';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';
import { useNavigate } from '@/lib/window/useNavigate';
import { ImpactSessionCard } from './ImpactSessionCard';
import { LessonDialog } from './LessonDialog';
import { useFeedback } from './useFeedback';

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
  const feedback = useFeedback(report.refresh);
  const navigate = useNavigate();
  const lessons = report.data?.lessons ?? [];
  const failures = report.data?.failures ?? [];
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
      ) : sessions.length === 0 && failures.length === 0 && lessons.length === 0 ? (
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
        sessions.length > 0 && (
          <p data-testid="impact-summary" className="max-w-3xl text-lg leading-relaxed">
            {report.data.sentence}
          </p>
        )
      )}
      {failures.length > 0 && (
        <section aria-label="Repeated failures" className="space-y-2">
          <h3 className="font-semibold">Repeated failures</h3>
          {failures.map((f) => (
            <div
              key={f.id}
              className="flex flex-wrap items-center gap-2 rounded-lg border bg-card p-3 text-sm"
            >
              <div className="mr-auto">
                <p className="font-medium">
                  {f.operation} failed {f.count} times
                </p>
                <p className="text-muted-foreground text-xs">
                  {f.project} · {f.reason}
                </p>
              </div>
              {f.fixUnavailable ? (
                <span className="text-muted-foreground">Could not check for a fix</span>
              ) : f.fix ? (
                <Button
                  size="sm"
                  variant="link"
                  onClick={() => navigate?.({ kind: 'vault', path: f.fix })}
                >
                  Open fix
                </Button>
              ) : (
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() =>
                    feedback.setDraft({
                      source: f.id,
                      project: f.project,
                      lesson: '',
                      when: f.operation,
                    })
                  }
                >
                  Remember this
                </Button>
              )}
              {f.remembered && (
                <Button
                  size="sm"
                  variant="ghost"
                  disabled={feedback.busy}
                  onClick={() => f.remembered && feedback.mark(f.remembered)}
                >
                  Undo
                </Button>
              )}
            </div>
          ))}
        </section>
      )}
      {lessons.length > 0 && (
        <section className="space-y-2" aria-label="Remembered lessons">
          <h3 className="font-semibold">Remembered lessons</h3>
          {lessons.map((l) => (
            <div
              className="flex flex-wrap items-center gap-2 rounded-lg border bg-card p-3 text-sm"
              key={l.source}
            >
              <span className="mr-auto">
                {l.project} · {l.when}
                {l.unavailable && ' (changed or unavailable)'}
              </span>
              <Button
                size="sm"
                variant="link"
                disabled={l.unavailable}
                onClick={() => navigate?.({ kind: 'vault', path: l.lesson })}
              >
                Open lesson
              </Button>
              <Button
                size="sm"
                variant="ghost"
                disabled={feedback.busy}
                onClick={() => feedback.mark(l.source)}
              >
                Undo
              </Button>
            </div>
          ))}
        </section>
      )}
      <LessonDialog feedback={feedback} />
      <div className="grid gap-3">
        {sessions.map((s) => (
          <ImpactSessionCard
            key={`${s.id}-${days}-${project}`}
            session={s}
            expanded={s.id === props.session}
            onSession={props.onSession}
            feedback={feedback}
          />
        ))}
      </div>
    </div>
  );
}
