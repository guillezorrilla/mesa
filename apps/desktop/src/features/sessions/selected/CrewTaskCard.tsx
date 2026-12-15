import { doingNow } from '@mesa/core/browser';
import { cn } from '@/lib/utils';
import { CrewCardActions } from './CrewCardActions';
import { CrewCardHeading } from './CrewCardHeading';
import type { NextStep } from './CrewNextStep';
import { type CrewCard, coordinatorWords } from './crewPlan';
import { WorkerMessageField } from './WorkerMessageField';

/** What happened to the card's last action, said on it; `merged` when a merge went through. */
export type CardOutcome = { text: string; failed: boolean; merged?: boolean };

export type CrewTaskCardProps = {
  card: CrewCard;
  now: number;
  /** Its open composer: a Message, or a Follow up's task. */
  composing?: 'message' | 'follow';
  onCompose: (follow: boolean) => void;
  next: NextStep;
  onSend: (text: string, form: HTMLFormElement) => void;
  onOpen: (id: string) => void;
  /** Stop its worker, once the person confirmed. */
  onStop: () => void;
  merging: boolean;
  /** The last action's outcome; a merge that went through reads "merged" in the state words. */
  outcome?: CardOutcome;
  onMerge: () => void;
  /** Start for a ready task; none where it cannot start (no project). */
  onStart?: () => void;
  starting: boolean;
};

/**
 * One Crew card (crewCards): its heading (CrewCardHeading); what its worker is doing now, or its
 * newest report once done; what else it waits for, by task title; its buttons (CrewCardActions);
 * then the last action's outcome and a composer to its worker (`mesa send`) or for its
 * follow-up (`mesa worker --follow`).
 */
export function CrewTaskCard(props: CrewTaskCardProps) {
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
      <CrewCardHeading card={card} now={props.now} merged={merged} onOpen={props.onOpen} />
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
      <CrewCardActions {...props} />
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
