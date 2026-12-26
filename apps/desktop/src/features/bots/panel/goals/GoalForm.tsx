import type { BotGoal } from '@mesa/core';
import { Plus, Undo2 } from 'lucide-react';
import { useId } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { useAct } from '@/lib/calls/useAct';
import type { GoalMove } from '@/lib/client/bots/botWork';
import { MoveMenu } from './MoveMenu';
import { type DraftRow, useGoalDraft } from './useGoalDraft';

const TOLD: Record<GoalMove, string> = {
  pause: 'Will be paused',
  resume: 'Will be resumed',
  done: 'Will be marked as finished',
  reopen: 'Will be reopened',
  remove: 'Will be removed with its readings',
};

/** A goal's card as a form: its text and its milestones, under one Save. */
export function GoalForm(props: {
  bot: string;
  goal: BotGoal;
  onDone: () => void;
  onChanged: () => Promise<void>;
}) {
  const draft = useGoalDraft(props.bot, props.goal);
  const { act, acting } = useAct();
  const id = useId();
  return (
    <form
      aria-label={`Edit ${props.goal.text}`}
      className="space-y-4 rounded-lg border border-primary p-3.5"
      onSubmit={(event) => {
        event.preventDefault();
        void act(async () => {
          const saved = await draft.save();
          await props.onChanged();
          if (saved) props.onDone();
          return undefined;
        });
      }}
    >
      <div className="space-y-2">
        <Label htmlFor={`${id}-goal`}>Goal</Label>
        <Textarea
          id={`${id}-goal`}
          rows={2}
          autoFocus
          value={draft.text}
          onChange={({ target }) => draft.setText(target.value)}
        />
      </div>
      <fieldset className="space-y-3">
        <legend className="mb-2 font-medium text-sm">Milestones</legend>
        {draft.rows.map((row, at) => (
          <MilestoneFieldsRow
            key={row.key}
            row={row}
            place={at + 1}
            onChange={(next) => draft.change(row.key, next)}
            onMove={(move) =>
              move === 'remove' && !row.id ? draft.drop(row.key) : draft.change(row.key, { move })
            }
          />
        ))}
        <Button type="button" size="xs" variant="ghost" onClick={draft.add}>
          <Plus aria-hidden /> Add a milestone
        </Button>
      </fieldset>
      <div className="flex justify-end gap-2 border-t pt-3">
        <Button type="button" size="sm" variant="ghost" onClick={props.onDone}>
          Cancel
        </Button>
        <Button type="submit" size="sm" disabled={acting || !draft.ready}>
          Save goal
        </Button>
      </div>
    </form>
  );
}

function MilestoneFieldsRow(props: {
  row: DraftRow;
  place: number;
  onChange: (next: Partial<DraftRow>) => void;
  onMove: (move: GoalMove | undefined) => void;
}) {
  const { row, place } = props;
  const off = row.move === 'remove';
  const field = (key: 'text' | 'measure' | 'target', name: string, className: string) => (
    <Input
      aria-label={`Milestone ${place}: ${name.toLowerCase()}`}
      placeholder={name}
      required={key !== 'target' && !off}
      disabled={off}
      className={className}
      value={row[key]}
      onChange={({ target }) => props.onChange({ [key]: target.value })}
    />
  );
  return (
    <div className="flex items-start gap-1">
      <div className="grid min-w-0 flex-1 grid-cols-[minmax(0,1fr)_8rem] gap-1.5">
        {field('text', 'What is to be reached', 'col-span-2 h-8')}
        {field('measure', 'What is counted', 'h-8 text-xs md:text-xs')}
        {field('target', 'Target', 'h-8 text-xs md:text-xs')}
        {row.move && (
          <p role="status" className="col-span-2 text-muted-foreground text-xs">
            {TOLD[row.move]}
          </p>
        )}
      </div>
      {row.move ? (
        <IconButton
          label={`Milestone ${place}: undo`}
          icon={Undo2}
          onClick={() => props.onMove(undefined)}
        />
      ) : (
        <MoveMenu label={`Milestone ${place} menu`} state={row.state} onMove={props.onMove} />
      )}
    </div>
  );
}
