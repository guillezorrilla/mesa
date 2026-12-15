import type { AgentLimits } from '@mesa/core';
import { Muted } from '@/components/Muted';
import { isStale } from './agentLimits';
import { balanceText, gaugeOf } from './limitText';
import { PlanLimitList } from './PlanLimitList';
import type { PercentShown } from './percentShown';

/** An agent's every window as a gauge, dimmed once its reading is stale, and its credit balance. */
export function AgentGauges(props: { agent: AgentLimits; now: number; shown?: PercentShown }) {
  const { agent, now } = props;
  return (
    <>
      <PlanLimitList
        limits={(agent.limits ?? []).map((limit) => gaugeOf(limit, now))}
        shown={props.shown}
        className={isStale(agent, now) ? 'opacity-60' : undefined}
      />
      {agent.balance && <Muted size="xs">{balanceText(agent.balance)}</Muted>}
    </>
  );
}
