import { inTurn, sendable, stoppable } from '@mesa/core/browser';
import { GitMerge, Play } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import type { CrewCard } from '../crewPlan';
import { StopWorkerButton } from '../StopWorkerButton';
import type { ComposerKind } from '../WorkerMessageField';
import { CrewNextStep, type NextStep } from './CrewNextStep';

export type CrewCardActionsProps = {
  card: CrewCard;
  /** Its open composer: a Message, or a Follow up's task. */
  composing?: ComposerKind;
  onCompose: (kind: ComposerKind) => void;
  next: NextStep;
  onOpen: (id: string) => void;
  /** Stop its worker, once the person confirmed. */
  onStop: () => void;
  merging: boolean;
  onMerge: () => void;
  /** Start for a ready task; none where it cannot start (no project). */
  onStart?: () => void;
  starting: boolean;
};

/**
 * A Crew card's buttons: its next step once settled (CrewNextStep), Open worker and Message,
 * Merge into parent and Stop, or Start for a ready task.
 */
export function CrewCardActions(props: CrewCardActionsProps) {
  const { card } = props;
  const worker = card.worker;
  return (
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
            onClick={() => props.onCompose('message')}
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
            <StopWorkerButton
              title={card.title}
              disabled={!stoppable(worker)}
              onStop={props.onStop}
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
  );
}
