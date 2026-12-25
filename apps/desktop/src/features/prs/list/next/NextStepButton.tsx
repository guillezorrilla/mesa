import type { PrRow } from '@mesa/core';
import { Button } from '@/components/ui/button';
import { StartReview } from '../../pullRequest/start/StartReview';
import type { RowReview } from '../../reviewSessions';
import { MergeStep } from './MergeStep';
import { nextStep, ON_THE_PR, type PrStep } from './nextStep';

/** A row's one button: its next step, filled only on the row to begin with (`lead`). */
export function NextStepButton(props: {
  pr: PrRow;
  review?: RowReview;
  lead: boolean;
  /** The agent the project reviews with; undefined until it is read. */
  agent: string | null | undefined;
  onOpen: (step: PrStep) => void;
  /** Reads the list again once the step changed it. */
  onChanged: () => Promise<void>;
}) {
  const { pr, review } = props;
  const variant = props.lead ? 'default' : 'outline';
  const step = nextStep(pr, review);
  if (step === 'start')
    return (
      <StartReview
        pr={pr}
        round="first"
        live={review?.live}
        agent={props.agent}
        variant={variant}
        noIcon
      />
    );
  if (step === 'merge') return <MergeStep pr={pr} variant={variant} onMerged={props.onChanged} />;
  return (
    <Button
      size="sm"
      variant={variant}
      className="min-w-28"
      data-testid={`step-${step}`}
      onClick={() => props.onOpen(step)}
    >
      {ON_THE_PR[step]}
    </Button>
  );
}
