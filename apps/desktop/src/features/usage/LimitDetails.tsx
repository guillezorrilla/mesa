import type { AgentLimits } from '@mesa/core';
import { timeAgo } from '@mesa/core/browser';
import { RefreshCw } from 'lucide-react';
import { IconButton } from '@/components/IconButton';
import { Muted } from '@/components/Muted';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { AgentMark } from './AgentLabel';
import { balanceText, gaugeOf, isStale } from './limitText';
import { type PercentShown, PlanLimitList } from './PlanLimitList';

/**
 * One agent's plan limits, as the status bar's hover shows them (#1315, the chat's gauges): its
 * plan and Refresh, every window a gauge with its reset, its credit balance, the reading's age
 * (amber and the gauges dimmed once stale) and Open Usage.
 */
export function LimitDetails(props: {
  agent: AgentLimits;
  shown?: PercentShown;
  refreshing: boolean;
  onRefresh: () => void;
  onUsage: () => void;
}) {
  const { agent } = props;
  const now = Date.now();
  const stale = isStale(agent, now);
  return (
    <div data-testid={`limit-details-${agent.agent}`} className="text-sm">
      <div className="flex items-center justify-between gap-2 px-4 pt-3 pb-2">
        <span className="flex min-w-0 items-center gap-2">
          <AgentMark agent={agent.agent} />
          <span className="truncate font-medium">{agent.name}</span>
          {agent.plan && (
            <span className="rounded border px-1.5 text-[11px] text-muted-foreground capitalize">
              {agent.plan}
            </span>
          )}
        </span>
        <IconButton
          label={`Refresh ${agent.name}`}
          icon={RefreshCw}
          size="icon-xs"
          disabled={props.refreshing}
          className={cn(props.refreshing && '[&_svg]:animate-spin')}
          onClick={props.onRefresh}
        />
      </div>
      <div className="space-y-2 px-4 pb-3">
        <PlanLimitList
          limits={(agent.limits ?? []).map((limit) => gaugeOf(limit, now))}
          shown={props.shown}
          className={cn(stale && 'opacity-60')}
        />
        {agent.balance && <Muted size="xs">{balanceText(agent.balance)}</Muted>}
      </div>
      <div className="flex items-center justify-between gap-2 border-t px-4 py-1.5 text-xs">
        <span className={cn('text-muted-foreground', stale && 'text-state-waiting')}>
          {agent.at && `Read ${timeAgo(agent.at, now)}`}
        </span>
        <Button size="sm" variant="ghost" className="h-7 text-xs" onClick={props.onUsage}>
          Open Usage
        </Button>
      </div>
    </div>
  );
}
