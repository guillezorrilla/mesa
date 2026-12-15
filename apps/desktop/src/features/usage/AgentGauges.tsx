import type { AgentLimits } from '@mesa/core';
import { isStale } from './agentLimits';
import { LimitNotes } from './LimitNotes';
import { gaugeOf } from './limitText';
import { PlanLimitList } from './PlanLimitList';
import type { PercentShown } from './percentShown';

/** An agent's every window as a gauge, dimmed once its reading is stale, and its notes. */
export function AgentGauges(props: { agent: AgentLimits; now: number; shown?: PercentShown }) {
  const { agent, now } = props;
  const limits = agent.limits ?? [];
  return (
    <>
      <PlanLimitList
        limits={limits.map((limit) => gaugeOf(limit, now))}
        shown={props.shown}
        className={isStale(agent, now) ? 'opacity-60' : undefined}
      />
      <LimitNotes agent={agent} windows={limits} now={now} />
    </>
  );
}
