import { asleep, doingNow, inTurn, sendable, stoppable } from '@mesa/core/browser';
import { GitMerge, Moon, Play, Square } from 'lucide-react';
import { IconButton } from '@/components/IconButton';
import { Stat } from '@/components/Stat';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { StateIcon } from '../StateIcon';
import { stateTone } from '../stateTone';
import { CrewNextStep, type NextStep } from './CrewNextStep';
import { type CrewCard, coordinatorWords, PHASE_STATE, phaseWords } from './crewPlan';
import { WorkerMessageField } from './WorkerMessageField';

/** What happened to the card's last action, said on it; `merged` when a merge went through. */
export type CardOutcome = { text: string; failed: boolean; merged?: boolean };

/**
 * One Crew card (crewCards): its state icon, title (a link that opens its worker), state in words
 * and diff counts; what its worker is doing now, or its newest report once done; what else it
 * waits for, by task title; then its next step once settled (CrewNextStep: Follow up, Retry here),
 * Open worker and Message (a composer to it, `mesa send`; or the follow-up's, `mesa worker
 * --follow`), Merge into parent and Stop, or Start for a ready task. An asleep worker's state
 * words end with an asleep chip.
 */
export function CrewTaskCard(props: {
  card: CrewCard;
  now: number;
  /** Its open composer: a Message, or a Follow up's task. */
  composing?: 'message' | 'follow';
  onCompose: (follow: boolean) => void;
  next: NextStep;
  onSend: (text: string, form: HTMLFormElement) => void;
  onOpen: (id: string) => void;
  onStop: () => void;
  merging: boolean;
  /** The last action's outcome; a merge that went through reads "merged" in the state words. */
  outcome?: CardOutcome;
  onMerge: () => void;
  /** Start for a ready task; none where it cannot start (no project). */
  onStart?: () => void;
  starting: boolean;
}) {
  const { card } = props;
  const worker = card.worker;
  const merged = Boolean(props.outcome?.merged);
  const following = props.composing === 'follow';
  const doing = worker && doingNow(worker);
  const report = worker?.report;
  const also = card.phase === 'needs-you' && card.waitsFor.length > 0;
  return (
    <article
      data-testid="crew-card"
      data-phase={card.phase}
      className={cn(
        'mx-2 grid gap-2 rounded-lg border p-3',
        card.phase === 'working' && 'border-state-working/40 bg-state-working/5',
        !worker && 'border-dashed',
      )}
    >
      <div className="flex min-w-0 items-start gap-2.5">
        <StateIcon state={PHASE_STATE[card.phase]} className="mt-0.5 size-4" />
        <div className="grid min-w-0 flex-1 gap-0.5">
          {worker ? (
            <button
              type="button"
              className="truncate text-left text-[13px] font-medium hover:underline focus-visible:outline-2 focus-visible:outline-ring"
              title={`Open ${card.title}`}
              onClick={() => props.onOpen(worker.id)}
            >
              {card.title}
            </button>
          ) : (
            <span className="truncate text-[13px] font-medium">{card.title}</span>
          )}
          <span
            data-testid="crew-card-state"
            className={cn('text-xs', stateTone(PHASE_STATE[card.phase]).ink)}
          >
            {phaseWords(card, props.now, merged)}
            {worker && asleep(worker) && (
              <span
                data-testid="crew-card-asleep"
                className="ml-1.5 inline-flex items-center gap-1 rounded-full border px-1.5 text-[11px] text-muted-foreground"
              >
                <span className="sr-only">, </span>
                <Moon aria-hidden className="size-3" />
                asleep
              </span>
            )}
          </span>
        </div>
        {worker?.diff && <Stat className="text-[11px]" {...worker.diff} />}
      </div>
      {card.phase === 'working' && doing ? (
        <p className="ml-6.5 truncate font-mono text-xs text-state-working" title={doing}>
          Now: {doing}
        </p>
      ) : report ? (
        <p className="ml-6.5 line-clamp-2 whitespace-pre-line text-xs" title={report.message}>
          {report.message}
        </p>
      ) : (
        doing && <p className="ml-6.5 truncate text-xs text-muted-foreground">{doing}</p>
      )}
      {coordinatorWords(worker) && (
        <p
          data-testid="crew-card-coordinator"
          className="ml-6.5 truncate text-xs text-muted-foreground"
        >
          {coordinatorWords(worker)}
        </p>
      )}
      {report?.details && (
        <p
          data-testid="crew-report-details"
          className="ml-6.5 truncate font-mono text-[11px] text-muted-foreground"
          title={report.details}
        >
          details: {report.details}
        </p>
      )}
      {(also || (!worker && card.phase !== 'done')) && (
        <p data-testid="crew-card-waits" className="ml-6.5 text-xs text-muted-foreground">
          {also && `Also waits for ${card.waitsFor.join(', ')}.`}
          {also && !worker && ' '}
          {!worker && 'No worker yet.'}
        </p>
      )}
      <div className="ml-6.5 flex min-w-0 items-center gap-3 text-xs">
        <CrewNextStep card={card} busy={props.starting} {...props.next} />
        {worker && (
          <>
            <button
              type="button"
              className="text-state-working hover:underline"
              onClick={() => props.onOpen(worker.id)}
            >
              Open worker
            </button>
            <button
              type="button"
              aria-pressed={props.composing === 'message'}
              disabled={!sendable(worker)}
              className="text-state-working hover:underline disabled:text-muted-foreground disabled:no-underline"
              onClick={() => props.onCompose(false)}
            >
              Message
            </button>
            <span className="ml-auto flex items-center">
              <IconButton
                label={`Merge ${card.title} into parent`}
                icon={GitMerge}
                size="icon-xs"
                disabled={props.merging || !worker.branch || inTurn(worker)}
                onClick={props.onMerge}
              />
              <IconButton
                label={`Stop ${card.title}`}
                icon={Square}
                size="icon-xs"
                disabled={!stoppable(worker)}
                onClick={props.onStop}
              />
            </span>
          </>
        )}
        {card.task?.state === 'ready' && (
          <Button
            size="xs"
            variant="outline"
            aria-label={`Start ${card.title}`}
            disabled={!props.onStart || props.starting}
            title={props.onStart ? undefined : 'A General session has no project to start in'}
            onClick={props.onStart}
          >
            <Play aria-hidden /> Start
          </Button>
        )}
      </div>
      {props.outcome && (
        <p
          role={props.outcome.failed ? 'alert' : 'status'}
          className={cn(
            'ml-6.5 text-xs',
            props.outcome.failed ? 'text-state-failed' : 'text-muted-foreground',
          )}
        >
          {props.outcome.text}
        </p>
      )}
      {following && (
        <p className="ml-6.5 text-[11px] text-muted-foreground">
          Follow-up task for {card.title}; its worker reports again.{' '}
          <code className="font-mono">mesa worker --follow</code>
        </p>
      )}
      {props.composing && worker && (
        <WorkerMessageField
          title={card.title}
          follow={following}
          onSend={props.onSend}
          className="ml-6.5"
        />
      )}
    </article>
  );
}
