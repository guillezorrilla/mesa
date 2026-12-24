import type { BotGoal } from '@mesa/core';
import { relativeAgo, upperFirst } from '@mesa/core/browser';
import { ChevronDown, ChevronUp } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Muted } from '@/components/text/Muted';
import type { GoalMove } from '@/lib/client/bots/botWork';
import { useNow } from '@/lib/time/useNow';
import { longDay } from '../../when';
import { GoalForm } from './GoalForm';
import { MilestoneRow } from './MilestoneRow';
import { MoveMenu } from './MoveMenu';

/** Since when the bot works toward it, and when it last took a reading of it. */
function dates({ createdAt, milestones }: BotGoal, now: number) {
  const since = createdAt && `Since ${longDay(createdAt)}`;
  const read = milestones
    .flatMap(({ readings }) => readings.at(-1)?.at ?? [])
    .sort()
    .at(-1);
  const checked = read ? `checked ${relativeAgo(read, now)}` : 'not checked yet';
  return upperFirst([since, checked].filter(Boolean).join(', '));
}

const reached = ({ milestones }: BotGoal) =>
  milestones.length
    ? `${milestones.filter(({ state }) => state === 'done').length} of ${milestones.length} reached`
    : 'No milestones';

/**
 * A goal at work: how far each milestone is, and its form in its place while it is edited. One
 * `folded` is a line with how much of it is reached, until it is opened.
 */
export function GoalCard(props: {
  bot: string;
  goal: BotGoal;
  folded?: boolean;
  disabled: boolean;
  onMove: (to: GoalMove) => void;
  onChanged: () => Promise<void>;
  children?: ReactNode;
}) {
  const now = useNow();
  const { goal } = props;
  const [open, setOpen] = useState(!props.folded);
  const [editing, setEditing] = useState(false);
  if (editing)
    return (
      <GoalForm
        bot={props.bot}
        goal={goal}
        onDone={() => setEditing(false)}
        onChanged={props.onChanged}
      />
    );
  if (!open)
    return (
      <button
        type="button"
        aria-expanded={false}
        className="flex w-full items-center gap-2 rounded-lg border px-3.5 py-3 text-left text-sm hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring"
        onClick={() => setOpen(true)}
      >
        <span className="min-w-0 flex-1 truncate font-medium">{goal.text}</span>
        <span className="shrink-0 text-muted-foreground text-xs">{reached(goal)}</span>
        <ChevronDown aria-hidden className="size-4 shrink-0" />
      </button>
    );
  return (
    <article aria-label={goal.text} className="space-y-3 rounded-lg border p-3.5">
      <header className="flex items-start gap-1">
        <div className="min-w-0 flex-1">
          <h3 className="font-semibold text-[15px]">{goal.text}</h3>
          <Muted size="xs">{dates(goal, now)}</Muted>
        </div>
        {props.folded && (
          <IconButton label={`Fold ${goal.text}`} icon={ChevronUp} onClick={() => setOpen(false)} />
        )}
        <MoveMenu
          label={`${goal.text} menu`}
          state={goal.state}
          disabled={props.disabled}
          onEdit={() => setEditing(true)}
          onMove={props.onMove}
        />
      </header>
      {goal.milestones.length ? (
        <ul className="space-y-3.5">
          {goal.milestones.map((milestone) => (
            <MilestoneRow key={milestone.id} milestone={milestone} />
          ))}
        </ul>
      ) : (
        <Muted>No milestones yet. The bot proposes some, or add your own with Edit.</Muted>
      )}
      {props.children}
    </article>
  );
}
