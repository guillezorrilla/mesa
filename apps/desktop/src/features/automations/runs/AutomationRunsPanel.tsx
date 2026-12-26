import type { AutomationRun } from '@mesa/core';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { BotMark } from '@/features/bots/avatar/BotMark';
import { botLabel } from '@/features/bots/botName';
import { useBotsContext } from '@/features/bots/useBots';
import { stamp } from '@/features/bots/when';
import { useNow } from '@/lib/time/useNow';
import { useNavigate } from '@/lib/window/useNavigate';
import { ResumeBotButton } from './ResumeBotButton';
import { heldBy, runMark, startedBy } from './runWords';

/** The session a run started or typed into, else the one its rule names. */
const sessionOf = (run: AutomationRun) =>
  typeof run.result?.session === 'string' ? run.result.session : run.rule.session;

const open = (run: AutomationRun) => run.status === 'pending' || run.status === 'queued';

/** Waiting approvals and the latest saved results. */
export function AutomationRunsPanel(props: {
  runs: AutomationRun[];
  acting: boolean;
  onChanged: () => void;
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
      <SectionLabel>Run history</SectionLabel>
      {visible.length ? (
        <ul className="divide-y border-t">
          {visible.map((run) => (
            <RunRow
              onChanged={props.onChanged}
              key={run.id}
              run={run}
              acting={props.acting}
              onAction={props.onAction}
            />
          ))}
        </ul>
      ) : (
        <Muted>No runs yet.</Muted>
      )}
    </section>
  );
}

/** One run: what started it, how it went, and what can be done with it now. */
function RunRow(props: {
  run: AutomationRun;
  acting: boolean;
  onChanged: () => void;
  onAction: (action: 'approve' | 'cancel', id: string) => void;
}) {
  const now = useNow();
  const { run, acting, onAction } = props;
  const navigate = useNavigate();
  const bots = useBotsContext();
  const held = heldBy(run, bots);
  const { label, icon: Icon, ink } = runMark(run, bots);
  const { what, on } = startedBy(run);
  const { url, excerpt } = run.trigger;
  const session = sessionOf(run);
  const count = (key: string) => (run.result?.[key] as string[] | undefined)?.length ?? 0;
  return (
    <li data-testid="automation-run" className="space-y-2 py-3 text-sm">
      <div className="min-w-0 flex-1 space-y-1">
        <p className="flex flex-wrap items-center gap-2">
          <BotMark session={session} />
          <span className={`flex items-center gap-1 font-medium ${ink}`}>
            <Icon aria-hidden className="size-4 shrink-0" />
            {label}
          </span>
          <time
            dateTime={run.trigger.at}
            className="ml-auto text-xs tabular-nums text-muted-foreground"
          >
            {stamp(run.trigger.at, now)}
          </time>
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
        {held ? (
          <p>{botLabel(held)} is paused. This run will wait until you resume the bot.</p>
        ) : (
          run.reason && <p className="break-words text-muted-foreground">{run.reason}</p>
        )}
        {Array.isArray(run.result?.checked) && (
          <p className="text-muted-foreground">
            Checked {count('checked')}, skipped {count('skipped')}, refreshed {count('refreshed')}
          </p>
        )}
      </div>
      <div>
        {open(run) ? (
          <div className="flex flex-wrap gap-2">
            {bots && held && (
              <ResumeBotButton bots={bots} name={held} onChanged={props.onChanged} />
            )}
            <Button
              size="sm"
              variant="ghost"
              disabled={acting}
              aria-label={`Cancel ${run.rule.name}`}
              onClick={() => onAction('cancel', run.id)}
            >
              Cancel
            </Button>
            {run.status === 'pending' && (
              <Button
                size="sm"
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
              size="sm"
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
