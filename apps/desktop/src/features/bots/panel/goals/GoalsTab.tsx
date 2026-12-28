import type { BotGoal } from '@mesa/core';
import { useState } from 'react';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import type { GoalMove } from '@/lib/client/bots/botWork';
import type { BotWork } from '../useBotWork';
import { AddGoal } from './AddGoal';
import { GoalCard } from './GoalCard';
import { GoalReports } from './GoalReports';
import { MoveMenu } from './MoveMenu';
import { MOVES } from './moves';
import { RemoveGoalDialog } from './RemoveGoalDialog';

/** What the bot works toward: the first goal open, the next ones a line, the rest folded away. */
export function GoalsTab({ work }: { work: Pick<BotWork, 'bot' | 'detail' | 'refresh'> }) {
  const { name } = work.bot;
  const run = useRun();
  const { act, acting } = useAct();
  const reports = useCommand('bots.reports', { name });
  const [removing, setRemoving] = useState<BotGoal>();
  const goals = work.detail?.goals;
  if (!goals) return <Muted className="p-4">Loading its goals...</Muted>;
  const active = goals.filter(({ state }) => state === 'active');
  const away = goals.filter(({ state }) => state !== 'active');
  const move = (goal: BotGoal, to: GoalMove) =>
    void act(async () => {
      if (await run('bots.goalMove', { name, id: goal.id, to })) {
        setRemoving(undefined);
        await work.refresh();
      }
      return undefined;
    });
  const asked = (goal: BotGoal) => (to: GoalMove) =>
    to === 'remove' ? setRemoving(goal) : move(goal, to);
  const notes = <GoalReports reports={reports.data ?? []} />;
  return (
    <div className="space-y-3 p-4">
      {!goals.length && (
        <Muted>No goal yet. With one, it takes readings, reports, and can work by itself.</Muted>
      )}
      {active.map((goal, at) => (
        <GoalCard
          key={goal.id}
          bot={name}
          goal={goal}
          folded={at > 0}
          disabled={acting}
          onMove={asked(goal)}
          onChanged={work.refresh}
        >
          {at === 0 && notes}
        </GoalCard>
      ))}
      {!active.length && notes}
      {away.length > 0 && (
        <FoldGroup name="Done and paused" count={away.length} folded>
          <ul>
            {away.map((goal) => {
              const [[to, label]] = MOVES[goal.state] as [(typeof MOVES)['done'][number]];
              return (
                <li key={goal.id} className="flex items-center gap-1 py-0.5 text-sm">
                  <span className="min-w-0 flex-1 truncate" title={goal.text}>
                    {goal.text}
                    <span className="text-muted-foreground text-xs">
                      {goal.state === 'done' ? ', done' : ', paused'}
                    </span>
                  </span>
                  <Button
                    size="xs"
                    variant="outline"
                    disabled={acting}
                    aria-label={`${label} ${goal.text}`}
                    onClick={() => move(goal, to)}
                  >
                    {label}
                  </Button>
                  <MoveMenu
                    label={`${goal.text} menu`}
                    state={goal.state}
                    disabled={acting}
                    onMove={asked(goal)}
                  />
                </li>
              );
            })}
          </ul>
        </FoldGroup>
      )}
      <AddGoal bot={name} onChanged={work.refresh} />
      {removing && (
        <RemoveGoalDialog
          goal={removing}
          disabled={acting}
          onRemove={() => move(removing, 'remove')}
          onCancel={() => setRemoving(undefined)}
        />
      )}
    </div>
  );
}
