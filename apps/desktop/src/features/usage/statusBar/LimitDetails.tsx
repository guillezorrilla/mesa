import type { AgentLimits } from '@mesa/core';
import { limitStatusText, timeAgo } from '@mesa/core/browser';
import { RefreshCw } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { AgentLabel } from '../AgentLabel';
import { AgentGauges } from '../limits/AgentGauges';
import { isStale } from '../limits/agentLimits';
import { LimitNotes } from '../limits/LimitNotes';
import type { PercentShown } from '../limits/percentShown';

/**
 * One agent's plan limits, as the status bar's hover shows them (#1315, the chat's gauges): its
 * plan and Refresh all, every window a gauge with its reset, or its status in words with no
 * numbers, its notes (LimitNotes), the reading's age (amber and the gauges dimmed once stale) and
 * Open Usage.
 */
export function LimitDetails(props: {
  agent: AgentLimits;
  shown?: PercentShown;
  refreshing: boolean;
  onRefresh: () => void;
  onUsage: () => void;
}) {
  const { agent } = props;
  const now = useNow();
  const stale = isStale(agent, now);
  return (
    <div data-testid={`limit-details-${agent.agent}`} className="text-sm">
      <div className="flex items-center justify-between gap-2 px-4 pt-3 pb-2">
        <AgentLabel agent={agent} planBadge />
        <IconButton
          label="Refresh all"
          icon={RefreshCw}
          size="icon-xs"
          disabled={props.refreshing}
          className={cn(props.refreshing && '[&_svg]:animate-spin')}
          onClick={props.onRefresh}
        />
      </div>
      <div className="space-y-2 px-4 pb-3">
        {agent.limits?.length ? (
          <AgentGauges agent={agent} now={now} shown={props.shown} />
        ) : (
          <>
            <p>{limitStatusText(agent)}</p>
            <LimitNotes agent={agent} windows={[]} now={now} />
          </>
        )}
      </div>
      <div className="flex items-center justify-between gap-2 border-t px-4 py-1.5 text-xs">
        <span className={cn('text-muted-foreground', stale && 'text-state-waiting')}>
          {/* A failed read's time is when it was tried. */}
          {agent.at && `${agent.limits ? 'Read' : 'Checked'} ${timeAgo(agent.at, now)}`}
        </span>
        <Button size="sm" variant="ghost" className="h-7 text-xs" onClick={props.onUsage}>
          Open Usage
        </Button>
      </div>
    </div>
  );
}
