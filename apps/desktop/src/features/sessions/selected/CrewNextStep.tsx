import { CornerDownRight, RotateCcw } from 'lucide-react';
import type { ReactNode } from 'react';
import { SplitButton } from '@/components/SplitButton';
import { DropdownMenuItem } from '@/components/ui/dropdown-menu';
import type { CrewCard } from './crewPlan';

/** What a settled card's next step does: give its worker a follow-up, or retry its task. */
export type NextStep = {
  onFollow: () => void;
  onRetry: (reuse: boolean) => void;
  onKeepAwake: () => void;
};

/**
 * A settled card's one next step (design #1359 B): Follow up when its worker is done, Retry here
 * (in the worktree its worker left) when its task failed, Retry fresh in the menu; Keep awake in
 * the menu for a worker. Nothing for a card still under way.
 */
export function CrewNextStep(props: NextStep & { card: CrewCard; busy: boolean }) {
  const { card } = props;
  const worker = card.worker;
  const keep = worker && !worker.keepAwake && (
    <DropdownMenuItem onSelect={props.onKeepAwake}>
      Keep awake <span className="text-muted-foreground">skips its sleep</span>
    </DropdownMenuItem>
  );
  const step = nextStep(props, keep);
  if (!step) return null;
  return (
    <SplitButton
      size="xs"
      variant="outline"
      disabled={props.busy}
      testId={step.testId}
      menuTestId="crew-next-menu"
      menuLabel={`More ways on for ${card.title}`}
      onClick={step.onClick}
      menu={step.menu}
    >
      {step.label}
    </SplitButton>
  );
}

/** The step a settled card offers, its button and its menu; none for a card still under way. */
function nextStep(props: NextStep & { card: CrewCard }, keep: ReactNode) {
  const { card } = props;
  if (card.phase === 'failed' && card.task?.state === 'failed') {
    return {
      testId: 'crew-retry-here',
      onClick: () => props.onRetry(true),
      label: (
        <>
          <RotateCcw aria-hidden /> Retry here
        </>
      ),
      menu: (
        <>
          <DropdownMenuItem onSelect={() => props.onRetry(true)}>
            Retry here <span className="text-muted-foreground">keeps its worktree</span>
          </DropdownMenuItem>
          <DropdownMenuItem data-testid="crew-retry-fresh" onSelect={() => props.onRetry(false)}>
            Retry fresh <span className="text-muted-foreground">new branch</span>
          </DropdownMenuItem>
          {keep}
        </>
      ),
    };
  }
  if (card.phase === 'done' && card.worker) {
    return {
      testId: 'crew-follow-up',
      onClick: props.onFollow,
      label: (
        <>
          <CornerDownRight aria-hidden /> Follow up
        </>
      ),
      menu: keep || <DropdownMenuItem disabled>Kept awake</DropdownMenuItem>,
    };
  }
  return undefined;
}
