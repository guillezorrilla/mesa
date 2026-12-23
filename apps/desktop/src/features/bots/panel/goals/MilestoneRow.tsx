import type { BotGoalState, BotMilestone } from '@mesa/core';
import { Circle, CircleCheck, CirclePause, type LucideIcon } from 'lucide-react';
import { Sparkline } from '@/components/figures/Sparkline';
import { Muted } from '@/components/text/Muted';
import { Progress } from '@/components/ui/progress';
import { progress } from './progress';

const MARKS: Record<BotGoalState, { label: string; icon: LucideIcon; ink: string }> = {
  active: { label: 'Open', icon: Circle, ink: 'text-state-working' },
  paused: { label: 'Paused', icon: CirclePause, ink: 'text-muted-foreground' },
  done: { label: 'Reached', icon: CircleCheck, ink: 'text-state-idle' },
};
/** How many readings the line has room for. */
const SHOWN = 12;

/** A milestone: what is to be reached, its latest reading against its target, and how it moved. */
export function MilestoneRow({ milestone }: { milestone: BotMilestone }) {
  const { text, target, readings, measure } = milestone;
  const { icon: Icon, label, ink } = MARKS[milestone.state];
  const last = readings.at(-1);
  const { counts, goal, share, down } = progress(milestone);
  const from = readings[0]?.value;
  return (
    <li className="flex gap-2 text-sm">
      <Icon role="img" aria-label={label} className={`mt-0.5 size-4 shrink-0 ${ink}`} />
      <div className="min-w-0 flex-1">
        <p>{text}</p>
        {measure && (
          <Muted size="xs" data-testid="milestone-measure">
            Measured by {measure}
          </Muted>
        )}
        <div className="mt-1 flex items-end gap-3">
          <div className="min-w-0 flex-1 space-y-1.5">
            {last ? (
              <p className="text-muted-foreground" title={last.note}>
                <span className="font-semibold text-base text-foreground tabular-nums">
                  {last.value}
                </span>
                {target &&
                  (down
                    ? `${from && from !== last.value ? ` from ${from}` : ''}, target ${target}`
                    : ` of ${target}`)}
              </p>
            ) : (
              <Muted>{target ? `No reading yet, target ${target}` : 'No reading yet'}</Muted>
            )}
            {share !== undefined && (
              <Progress
                aria-label={`${text}: progress`}
                value={share * 100}
                className="h-1.5 bg-muted [&>[data-slot=progress-indicator]]:bg-state-working"
              />
            )}
          </div>
          {goal !== undefined && counts.length > 1 && (
            <Sparkline
              counts={counts.slice(-SHOWN)}
              target={goal}
              label={`Readings ${counts.slice(-SHOWN).join(', ')}, target ${goal}`}
              className="h-8 w-28 gap-0.5"
            />
          )}
        </div>
      </div>
    </li>
  );
}
