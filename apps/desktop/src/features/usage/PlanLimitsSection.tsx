import type { AgentLimits } from '@mesa/core';
import { limitStatusText, timeAgo } from '@mesa/core/browser';
import { Clock, RefreshCw } from 'lucide-react';
import { Muted } from '@/components/Muted';
import { SectionLabel } from '@/components/SectionLabel';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { AgentLabel } from './AgentLabel';
import { balanceText, gaugeOf, isStale } from './limitText';
import { PlanLimitList } from './PlanLimitList';
import { usePlanLimits } from './usePlanLimits';

/**
 * Usage's Plan limits (#1315): a column per installed agent with every window a gauge and its
 * reset, a stale reading's age with Refresh, and "No reading yet" for an agent with none.
 */
export function PlanLimitsSection() {
  const { agents, loading, refreshing, refreshAll } = usePlanLimits();
  const now = Date.now();
  const refresh = () => void refreshAll();
  return (
    <section aria-label="Plan limits" className="space-y-3 rounded-lg border bg-background p-4">
      <div className="flex items-center justify-between">
        <SectionLabel>Plan limits</SectionLabel>
        <Button
          size="sm"
          variant="ghost"
          className="h-7 text-xs"
          disabled={refreshing}
          onClick={refresh}
        >
          <RefreshCw aria-hidden className={cn('size-3.5', refreshing && 'animate-spin')} />
          Refresh
        </Button>
      </div>
      {loading && <Muted size="xs">Loading plan limits...</Muted>}
      {agents?.length === 0 && (
        <Muted size="xs">No Claude Code, Codex or Antigravity is installed.</Muted>
      )}
      {!!agents?.length && (
        <div className="grid gap-x-6 gap-y-4 sm:grid-cols-3">
          {agents.map((agent) => (
            <AgentColumn key={agent.agent} agent={agent} now={now} onRefresh={refresh} />
          ))}
        </div>
      )}
    </section>
  );
}

function AgentColumn(props: { agent: AgentLimits; now: number; onRefresh: () => void }) {
  const { agent, now } = props;
  const stale = isStale(agent, now);
  return (
    <div data-testid={`limits-${agent.agent}`} className="min-w-0 space-y-3 text-sm">
      <AgentLabel agent={agent} />
      {agent.limits?.length ? (
        <>
          <PlanLimitList
            limits={agent.limits.map((limit) => gaugeOf(limit, now))}
            className={cn(stale && 'opacity-60')}
          />
          {agent.balance && <Muted size="xs">{balanceText(agent.balance)}</Muted>}
          {stale && agent.at && (
            <p className="flex items-center gap-1 text-xs text-state-waiting">
              <Clock aria-hidden className="size-3" />
              Read {timeAgo(agent.at, now)}.
              <button type="button" className="underline" onClick={props.onRefresh}>
                Refresh
              </button>
            </p>
          )}
        </>
      ) : (
        <div className="space-y-1">
          <p>No reading yet</p>
          {agent.status && agent.status !== 'no-data' && (
            <Muted size="xs">{limitStatusText(agent)}</Muted>
          )}
        </div>
      )}
    </div>
  );
}
