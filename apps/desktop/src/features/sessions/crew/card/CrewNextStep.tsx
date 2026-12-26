import { CornerDownRight, RotateCcw } from 'lucide-react';
import type { ReactNode } from 'react';
import { SplitButton } from '@/components/controls/SplitButton';
import { DropdownMenuItem } from '@/components/ui/dropdown-menu';
import type { CrewCard } from '../crewPlan';

/** What a settled card's next step does: give its worker a follow-up, or retry its task. */
export type NextStep = {
  onFollow: () => void;
  onRetry: (reuse: boolean) => void;
  onKeepAwake: () => void;
};

type StepProps = NextStep & { card: CrewCard; busy: boolean };

/** The frame every next step shares: one outlined split button, its menu titled by the card. */
function NextStepButton(props: {
  card: CrewCard;
  busy: boolean;
  testId: string;
  onClick: () => void;
  menu: ReactNode;
  children: ReactNode;
}) {
  return (
    <SplitButton
      size="xs"
      variant="outline"
      disabled={props.busy}
      testId={props.testId}
      menuTestId="crew-next-menu"
      menuLabel={`More ways on for ${props.card.title}`}
      onClick={props.onClick}
      menu={props.menu}
    >
      {props.children}
    </SplitButton>
  );
}

/** Keep awake in a step's menu, for a worker not kept awake yet. */
function KeepAwakeItem(props: StepProps) {
  const worker = props.card.worker;
  if (!worker || worker.keepAwake) return null;
  return (
    <DropdownMenuItem onSelect={props.onKeepAwake}>
      Keep awake <span className="text-muted-foreground">skips its sleep</span>
    </DropdownMenuItem>
  );
}

/** A failed task's step: Retry here (in the worktree its worker left), Retry fresh in the menu. */
function RetryStep(props: StepProps) {
  return (
    <NextStepButton
      card={props.card}
      busy={props.busy}
      testId="crew-retry-here"
      onClick={() => props.onRetry(true)}
      menu={
        <>
          <DropdownMenuItem onSelect={() => props.onRetry(true)}>
            Retry here <span className="text-muted-foreground">keeps its worktree</span>
          </DropdownMenuItem>
          <DropdownMenuItem data-testid="crew-retry-fresh" onSelect={() => props.onRetry(false)}>
            Retry fresh <span className="text-muted-foreground">new branch</span>
          </DropdownMenuItem>
          <KeepAwakeItem {...props} />
        </>
      }
    >
      <RotateCcw aria-hidden /> Retry here
    </NextStepButton>
  );
}

/** A done worker's step: Follow up, with Keep awake (or Kept awake) in the menu. */
function FollowUpStep(props: StepProps) {
  const kept = props.card.worker?.keepAwake;
  return (
    <NextStepButton
      card={props.card}
      busy={props.busy}
      testId="crew-follow-up"
      onClick={props.onFollow}
      menu={
        kept ? (
          <DropdownMenuItem disabled>Kept awake</DropdownMenuItem>
        ) : (
          <KeepAwakeItem {...props} />
        )
      }
    >
      <CornerDownRight aria-hidden /> Follow up
    </NextStepButton>
  );
}

const STEPS = { retry: RetryStep, follow: FollowUpStep } as const;

/** Which step a card offers: none while it is still under way. */
const stepOf = (card: CrewCard): keyof typeof STEPS | undefined =>
  card.phase === 'failed' && card.task?.state === 'failed'
    ? 'retry'
    : card.phase === 'done' && card.worker
      ? 'follow'
      : undefined;

/**
 * A settled card's one next step (design #1359 B): Follow up when its worker is done, Retry here
 * when its task failed; Keep awake in the menu for a worker. Nothing for a card still under way.
 */
export function CrewNextStep(props: StepProps) {
  const step = stepOf(props.card);
  if (!step) return null;
  const Step = STEPS[step];
  return <Step {...props} />;
}
