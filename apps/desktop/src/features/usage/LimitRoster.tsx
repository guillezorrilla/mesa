import type { AgentLimits, Config } from '@mesa/core';
import { limitStatusText, limitTone, spanText } from '@mesa/core/browser';
import { RefreshCw } from 'lucide-react';
import { IconButton } from '@/components/IconButton';
import { Muted } from '@/components/Muted';
import { SegmentedControl } from '@/components/SegmentedControl';
import { Button } from '@/components/ui/button';
import { Progress } from '@/components/ui/progress';
import { toneIndicator } from '@/features/sessions/ContextBar';
import { cn } from '@/lib/utils';
import { AgentMark } from './AgentLabel';
import { balanceText, soonestReset } from './limitText';
import { type PercentShown, percentText } from './PlanLimitList';

type Layout = Config['appearance']['statusBarLayout'];

const LAYOUTS = [
  ['detailed', 'Detailed'],
  ['compact', 'Compact'],
] as const;
const PERCENTS = [
  ['used', '% used'],
  ['remaining', '% left'],
] as const;

/** `read 4m ago`, `read 2 to 11m ago`: how old the readings are. */
function readAges(agents: readonly AgentLimits[], now: number) {
  const ages = agents.flatMap((agent) =>
    agent.at ? [Math.max(0, Math.floor((now - Date.parse(agent.at)) / 60_000))] : [],
  );
  if (!ages.length) return '';
  const [low, high] = [Math.min(...ages), Math.max(...ages)];
  return low === high ? ` · read ${low}m ago` : ` · read ${low} to ${high}m ago`;
}

/**
 * The Usage popover (#1315, orca's roster): every installed agent as a row, tightest first (as
 * `mesa usage limits` sorts them), with its plan, soonest reset and a bar per window, or its status
 * in words; Detailed or Compact and % used or % left in plain sight; Refresh all, a refresh on each
 * row, and Open Usage.
 */
export function LimitRoster(props: {
  agents: readonly AgentLimits[];
  layout: Layout;
  shown: PercentShown;
  onLayout: (layout: Layout) => void;
  onShown: (shown: PercentShown) => void;
  refreshing: boolean;
  onRefresh: () => void;
  onUsage: () => void;
}) {
  const now = Date.now();
  return (
    <div data-testid="limit-roster" className="text-sm">
      <div className="flex items-center justify-between gap-2 px-4 pt-3">
        <h2 className="font-semibold">Plan limits</h2>
        <Button
          size="sm"
          variant="ghost"
          className="h-7 text-xs"
          disabled={props.refreshing}
          onClick={props.onRefresh}
        >
          <RefreshCw aria-hidden className={cn('size-3.5', props.refreshing && 'animate-spin')} />
          Refresh all
        </Button>
      </div>
      <div className="flex gap-2 border-b px-4 pt-2 pb-3">
        <SegmentedControl
          label="Layout"
          value={props.layout}
          options={LAYOUTS}
          onChange={props.onLayout}
        />
        <SegmentedControl
          label="Percent"
          value={props.shown}
          options={PERCENTS}
          onChange={props.onShown}
        />
      </div>
      <ul className="max-h-[60vh] divide-y overflow-y-auto">
        {props.agents.map((agent) => (
          <RosterRow
            key={agent.agent}
            agent={agent}
            layout={props.layout}
            shown={props.shown}
            now={now}
            refreshing={props.refreshing}
            onRefresh={props.onRefresh}
          />
        ))}
        {!props.agents.length && (
          <li className="px-4 py-6 text-center text-muted-foreground">
            No Claude Code, Codex or Antigravity is installed.
          </li>
        )}
      </ul>
      <div className="flex items-center justify-between gap-2 border-t px-4 py-2 text-xs text-muted-foreground">
        <span>Tightest first{readAges(props.agents, now)}</span>
        <Button size="sm" variant="outline" className="h-7 text-xs" onClick={props.onUsage}>
          Open Usage
        </Button>
      </div>
    </div>
  );
}

function RosterRow(props: {
  agent: AgentLimits;
  layout: Layout;
  shown: PercentShown;
  now: number;
  refreshing: boolean;
  onRefresh: () => void;
}) {
  const { agent, shown } = props;
  const soonest = soonestReset(agent);
  const tightest = agent.tightest ?? agent.limits?.[0];
  const windows = props.layout === 'detailed' ? (agent.limits ?? []) : tightest ? [tightest] : [];
  return (
    <li data-testid={`roster-${agent.agent}`} className="space-y-1.5 px-4 py-2.5">
      <div className="flex min-w-0 items-center gap-2">
        <AgentMark agent={agent.agent} />
        <span className="shrink-0 font-medium">{agent.name}</span>
        {agent.plan && (
          <span className="truncate text-muted-foreground capitalize">{agent.plan}</span>
        )}
        <IconButton
          label={`Refresh ${agent.name}`}
          icon={RefreshCw}
          size="icon-xs"
          disabled={props.refreshing}
          onClick={props.onRefresh}
        />
        <span className="ml-auto min-w-0 truncate text-xs text-muted-foreground">
          {agent.limits?.length
            ? soonest && `resets in ${spanText(Date.parse(soonest) - props.now)}`
            : limitStatusText(agent)}
        </span>
      </div>
      {windows.map((limit) => (
        <div
          key={limit.label}
          className="grid grid-cols-[7rem_1fr_2.5rem] items-center gap-2 text-xs"
        >
          <span className="truncate text-muted-foreground">{limit.window}</span>
          <Progress
            value={shown === 'used' ? limit.percent : 100 - limit.percent}
            aria-label={`${agent.name} ${limit.window}: ${percentText(limit.percent, shown)}`}
            className={cn('h-1.5', toneIndicator(limitTone(limit.percent)))}
          />
          <span className="text-right font-medium tabular-nums">
            {Math.round(shown === 'used' ? limit.percent : 100 - limit.percent)}%
          </span>
        </div>
      ))}
      {agent.balance && <Muted size="xs">{balanceText(agent.balance)}</Muted>}
    </li>
  );
}
