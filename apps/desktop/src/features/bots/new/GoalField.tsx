import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';

/** The goal of a new bot; Command and Enter make the bot. */
export function GoalField(props: {
  goal: string;
  onGoal: (goal: string) => void;
  placeholder?: string;
  rows: number;
  autoFocus?: boolean;
}) {
  return (
    <div className="space-y-2">
      <Label htmlFor="new-bot-goal">Goal</Label>
      <Textarea
        id="new-bot-goal"
        data-testid="new-bot-goal"
        autoFocus={props.autoFocus}
        rows={props.rows}
        className="min-h-9"
        value={props.goal}
        placeholder={props.placeholder}
        onChange={(event) => props.onGoal(event.target.value)}
        onKeyDown={(event) => {
          if (event.key !== 'Enter' || !event.metaKey) return;
          event.preventDefault();
          event.currentTarget.form?.requestSubmit();
        }}
      />
    </div>
  );
}
