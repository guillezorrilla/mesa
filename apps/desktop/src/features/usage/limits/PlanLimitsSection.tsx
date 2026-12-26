import type { AgentLimits } from '@mesa/core';
import { limitStatusText, timeAgo } from '@mesa/core/browser';
import { Clock } from 'lucide-react';
import { SectionLabel } from '@/components/layout/SectionLabel';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Working } from '@/components/status/Working';
import { Muted } from '@/components/text/Muted';
import { useNow } from '@/lib/time/useNow';
import { AgentLabel } from '../AgentLabel';
import { AgentGauges } from './AgentGauges';
import { isStale } from './agentLimits';
import { LimitNotes } from './LimitNotes';
import { NO_AGENTS } from './limitText';
import { RefreshLimitsButton } from './RefreshLimitsButton';
import type { PlanLimits } from './usePlanLimits';

/**
 * Usage's Plan limits (#1315): a column per installed agent with every window a gauge and its
 * reset, a stale reading's age with Refresh, and "No reading yet" for an agent with none.
 */
export function PlanLimitsSection({ limits }: { limits: PlanLimits }) {
  const { agents, loading, failed, refreshing, refreshAll } = limits;
  const now = useNow();
  const refresh = () => void refreshAll();
  return (
    <section aria-label="Plan limits" className="space-y-3 rounded-lg border bg-background p-4">
      <div className="flex items-center justify-between">
        <SectionLabel>Plan limits</SectionLabel>
        <RefreshLimitsButton label="Refresh" refreshing={refreshing} onRefresh={refresh} />
      </div>
      {loading && (
        <div className="flex justify-center py-3">
          <Working>Reading your plan limits</Working>
        </div>
      )}
      {failed && !loading && (
        <RetryAlert
          title="The plan limits could not be read"
          message={failed}
          onRetry={limits.reload}
        />
      )}
      {agents?.length === 0 && <Muted size="xs">{NO_AGENTS}</Muted>}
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
          <AgentGauges agent={agent} now={now} />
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
          {(agent.reason || (agent.status && agent.status !== 'no-data')) && (
            <Muted size="xs">{limitStatusText(agent)}</Muted>
          )}
          <LimitNotes agent={agent} windows={[]} now={now} />
        </div>
      )}
    </div>
  );
}
