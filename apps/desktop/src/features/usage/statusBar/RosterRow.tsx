import type { AgentLimits } from '@mesa/core';
import { limitStatusText } from '@mesa/core/browser';
import { AgentMark } from '@/components/figures/AgentMark';
import { soonestReset, tightestOf, windowsShown } from '../limits/agentLimits';
import { LimitBar } from '../limits/LimitBar';
import { LimitNotes } from '../limits/LimitNotes';
import { resetsIn } from '../limits/limitText';
import { type PercentShown, percentText, shownPercent } from '../limits/percentShown';
import { ResetCallout } from '../resets/ResetCallout';
import type { BarLayout } from './statusBarFit';

/**
 * One agent in the Usage popover: its plan, soonest reset and a bar per window (its tightest alone
 * when Compact), or its status in words, then its notes (LimitNotes). Codex with a limit hit offers its reset credits.
 */
export function RosterRow(props: {
  agent: AgentLimits;
  layout: BarLayout;
  shown: PercentShown;
  now: number;
  onChanged: () => void;
}) {
  const { agent, shown } = props;
  const soonest = soonestReset(agent);
  const windows = windowsShown(agent, props.layout, tightestOf(agent));
  return (
    <li data-testid={`roster-${agent.agent}`} className="space-y-1.5 px-4 py-2.5">
      <div className="flex min-w-0 items-center gap-2">
        <AgentMark agent={agent.agent} />
        <span className="shrink-0 font-medium">{agent.name}</span>
        {agent.plan && (
          <span className="truncate text-muted-foreground capitalize">{agent.plan}</span>
        )}
        <span className="ml-auto min-w-0 truncate text-xs text-muted-foreground">
          {agent.limits?.length
            ? soonest && `resets ${resetsIn(soonest, props.now)}`
            : limitStatusText(agent)}
        </span>
      </div>
      {windows.map((limit) => (
        <div
          key={limit.label}
          className="grid grid-cols-[7rem_1fr_2.5rem] items-center gap-2 text-xs"
        >
          <span className="truncate text-muted-foreground">{limit.window}</span>
          <LimitBar
            percent={limit.percent}
            shown={shown}
            aria-label={`${agent.name} ${limit.window}: ${percentText(limit.percent, shown)}`}
            className="h-1.5"
          />
          <span className="text-right font-medium tabular-nums">
            {shownPercent(limit.percent, shown)}
          </span>
        </div>
      ))}
      <LimitNotes agent={agent} windows={windows} now={props.now} />
      {agent.agent === 'codex' && <ResetCallout agent={agent} onChanged={props.onChanged} />}
    </li>
  );
}
