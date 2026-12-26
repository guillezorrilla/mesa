import type { AgentLimits, PlanLimitWindow } from '@mesa/core';
import { timeAgo } from '@mesa/core/browser';
import { Muted } from '@/components/text/Muted';
import { balanceText, failedCheckText, olderWindowsText } from './limitText';

/**
 * What an agent's bars do not say, under them in the details, the popover and Usage: which of the
 * `windows` shown are older than the rest, which have reset since they were read, its credit
 * balance, and why its last check failed.
 */
export function LimitNotes(props: {
  agent: AgentLimits;
  windows: readonly PlanLimitWindow[];
  now: number;
}) {
  const { agent, now } = props;
  const older = olderWindowsText(props.windows, now);
  const failed = failedCheckText(agent);
  return (
    <>
      {older && <Muted size="xs">{older}</Muted>}
      {!!agent.limits?.length && agent.resetSince && (
        <Muted size="xs">{agent.resetSince.join(', ')}: reset since the last reading</Muted>
      )}
      {agent.balance && (
        <Muted size="xs">
          {balanceText(agent.balance)}
          {agent.balanceAt && `, read ${timeAgo(agent.balanceAt, now)}`}
        </Muted>
      )}
      {failed && <p className="text-state-waiting text-xs">{failed}</p>}
    </>
  );
}
