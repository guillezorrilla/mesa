import type { BotGoal } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { ActionDialog } from '@/components/layout/ActionDialog';

/** Asks before a goal goes with all it measured. */
export function RemoveGoalDialog(props: {
  goal: BotGoal;
  disabled: boolean;
  onRemove: () => void;
  onCancel: () => void;
}) {
  const { text, milestones } = props.goal;
  const readings = milestones.flatMap((each) => each.readings).length;
  return (
    <ActionDialog
      testId="remove-goal-dialog"
      title="Remove this goal?"
      description={`${text}: its ${counted(milestones.length, 'milestone')} and their ${counted(readings, 'reading')} are deleted. To keep the history, mark it as finished.`}
      submit={{
        label: 'Remove goal',
        testId: 'remove-goal',
        disabled: props.disabled,
        variant: 'destructive',
      }}
      onCancel={props.onCancel}
      onSubmit={props.onRemove}
    />
  );
}
