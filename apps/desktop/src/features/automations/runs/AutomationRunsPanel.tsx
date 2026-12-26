import type { AutomationRun } from '@mesa/core';
import { projectLabel } from '@mesa/core/browser';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { BotMark } from '@/features/bots/avatar/BotMark';
import { stamp } from '@/features/bots/when';
import { useNow } from '@/lib/time/useNow';
import { useNavigate } from '@/lib/window/useNavigate';
import { RUN_MARKS, startedBy } from './runWords';

/** The session a run started or typed into, else the one its rule names. */
const sessionOf = (run: AutomationRun) =>
  typeof run.result?.session === 'string' ? run.result.session : run.rule.session;

const open = (run: AutomationRun) => run.status === 'pending' || run.status === 'queued';

/** Waiting approvals and the latest saved results. */
export function AutomationRunsPanel(props: {
  runs: AutomationRun[];
  acting: boolean;
  onAction: (action: 'approve' | 'cancel', id: string) => void;
}) {
  const visible = [
    ...props.runs.filter(open),
    ...props.runs
      .filter((run) => !open(run))
      .slice(-10)
      .reverse(),
  ];
  return (
    <section className="space-y-2" aria-label="Automation runs">
      <SectionLabel>Runs</SectionLabel>
      {visible.length ? (
        <ul className="divide-y rounded-lg border bg-card">
          {visible.map((run) => (
            <RunRow key={run.id} run={run} acting={props.acting} onAction={props.onAction} />
          ))}
        </ul>
      ) : (
        <Muted>No runs yet. Each one shows here once a rule fires.</Muted>
      )}
    </section>
  );
}

/** One run: what started it, how it went, and what can be done with it now. */
function RunRow(props: {
  run: AutomationRun;
  acting: boolean;
  onAction: (action: 'approve' | 'cancel', id: string) => void;
}) {
  const now = useNow();
  const { run, acting, onAction } = props;
  const navigate = useNavigate();
  const { label, icon: Icon, ink } = RUN_MARKS[run.status];
  const { what, on } = startedBy(run);
  const { url, excerpt } = run.trigger;
  const session = sessionOf(run);
  const count = (key: string) => (run.result?.[key] as string[] | undefined)?.length ?? 0;
  return (
    <li data-testid="automation-run" className="flex items-start gap-3 px-4 py-3 text-sm">
      <Icon aria-hidden className={`mt-0.5 size-4 shrink-0 ${ink}`} />
      <div className="min-w-0 flex-1 space-y-1">
        <p className="flex items-center gap-2">
          <BotMark session={session} />
          <span className="truncate font-medium">{run.rule.name}</span>
          <span className="truncate text-muted-foreground">{projectLabel(run.rule.project)}</span>
        </p>
        <p className="text-muted-foreground">
          {what}{' '}
          {on && url ? (
            <ExternalLink href={url} className="text-foreground hover:underline">
              {on}
            </ExternalLink>
          ) : (
            on
          )}
        </p>
        {excerpt && (
          <p className="line-clamp-2 break-words border-l-2 pl-3 text-foreground/85">{excerpt}</p>
        )}
        {run.reason && <p className="break-words text-muted-foreground">{run.reason}</p>}
        {Array.isArray(run.result?.checked) && (
          <p className="text-muted-foreground">
            Checked {count('checked')}, skipped {count('skipped')}, refreshed {count('refreshed')}
          </p>
        )}
      </div>
      <div className="flex shrink-0 flex-col items-end gap-2">
        <p className="text-muted-foreground text-xs leading-5">
          {label} ·{' '}
          <time dateTime={run.trigger.at} className="tabular-nums">
            {stamp(run.trigger.at, now)}
          </time>
        </p>
        {open(run) ? (
          <div className="flex gap-2">
            <Button
              size="xs"
              variant="ghost"
              disabled={acting}
              aria-label={`Cancel ${run.rule.name}`}
              onClick={() => onAction('cancel', run.id)}
            >
              Cancel
            </Button>
            {run.status === 'pending' && (
              <Button
                size="xs"
                disabled={acting}
                aria-label={`Approve ${run.rule.name}`}
                onClick={() => onAction('approve', run.id)}
              >
                Approve
              </Button>
            )}
          </div>
        ) : (
          session &&
          navigate && (
            <Button
              size="xs"
              variant="outline"
              aria-label={`Open the session of ${run.rule.name}`}
              onClick={() => navigate({ kind: 'session', id: session })}
            >
              Open session
            </Button>
          )
        )}
      </div>
    </li>
  );
}
