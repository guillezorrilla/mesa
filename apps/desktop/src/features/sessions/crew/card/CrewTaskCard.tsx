import { cn } from '@/lib/utils';
import type { CardOutcome } from '../crewPlan';
import { WorkerMessageField } from '../WorkerMessageField';
import { CrewCardActions, type CrewCardActionsProps } from './CrewCardActions';
import { CrewCardHeading } from './CrewCardHeading';
import { CrewCardNotes } from './CrewCardNotes';
import { TaskPins } from './TaskPins';

export type CrewTaskCardProps = CrewCardActionsProps & {
  now: number;
  onSend: (text: string, form: HTMLFormElement) => void;
  /** The last action's outcome; a merge that went through reads "merged" in the state words. */
  outcome?: CardOutcome;
};

/**
 * One Crew card (crewCards): its heading (CrewCardHeading), its notes (CrewCardNotes), its buttons
 * (CrewCardActions), then the last action's outcome and a composer to its worker (`mesa send`)
 * or for its follow-up (`mesa worker --follow`).
 */
export function CrewTaskCard(props: CrewTaskCardProps) {
  const { now, onSend, outcome, ...actions } = props;
  const { card } = props;
  const worker = card.worker;
  const merged = Boolean(outcome?.merged);
  const following = props.composing === 'follow';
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
      <CrewCardHeading card={card} now={now} merged={merged} onOpen={props.onOpen} />
      <CrewCardNotes card={card} />
      {card.task?.coordinator && (
        <TaskPins key={JSON.stringify([card.task.id, card.task.pins])} task={card.task} />
      )}
      <CrewCardActions {...actions} />
      {outcome && (
        <p
          role={outcome.failed ? 'alert' : 'status'}
          className={cn(
            'ml-6.5 text-xs',
            outcome.failed ? 'text-state-failed' : 'text-muted-foreground',
          )}
        >
          {outcome.text}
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
          kind={props.composing}
          onSend={onSend}
          className="ml-6.5"
        />
      )}
    </article>
  );
}
