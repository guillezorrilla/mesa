import type { AgentLimits, Config } from '@mesa/core';
import { limitTone } from '@mesa/core/browser';
import { cn } from '@/lib/utils';
import { standingLimit } from '../limits/agentLimits';
import { CHIP_MARK } from './chipTone';
import { LimitChip } from './LimitChip';
import { statusBarFit } from './statusBarFit';

/**
 * The status bar's chips (#1315): one per installed agent not hidden, tightest first,
 * styled and folded into +N to fit `width` (statusBarFit); +N and each chip open the Usage
 * popover. The bar and its Settings preview draw them.
 */
export function LimitChips(props: {
  agents: readonly AgentLimits[];
  appearance: Pick<
    Config['appearance'],
    'statusBarLayout' | 'statusBarPercent' | 'statusBarHidden'
  >;
  width: number;
  refreshing: boolean;
  rosterOpen: boolean;
  onRoster: (opener: HTMLElement) => void;
  onRefresh: () => void;
  onUsage: () => void;
}) {
  const { appearance } = props;
  // Every installed agent (the CLI leaves the rest out); one with no numbers shows its status.
  const agents = props.agents.filter(
    (agent) => !(appearance.statusBarHidden as readonly string[]).includes(agent.agent),
  );
  const fit = statusBarFit(
    props.width,
    agents.map((agent) => agent.limits?.length ?? 0),
    appearance.statusBarLayout,
  );
  const folded = agents.slice(fit.shown);
  const worst = limitTone(
    Math.max(0, ...folded.map((agent) => standingLimit(agent, fit.style)?.percent ?? 0)),
  );
  return (
    <>
      {agents.slice(0, fit.shown).map((agent) => (
        <LimitChip
          key={agent.agent}
          agent={agent}
          style={fit.style}
          shown={appearance.statusBarPercent}
          refreshing={props.refreshing}
          rosterOpen={props.rosterOpen}
          onRoster={props.onRoster}
          onRefresh={props.onRefresh}
          onUsage={props.onUsage}
        />
      ))}
      {folded.length > 0 && (
        <button
          type="button"
          aria-label={`${folded.length} more agents' plan limits`}
          onClick={(event) => props.onRoster(event.currentTarget)}
          className={cn(
            'h-5 shrink-0 rounded px-1.5 text-xs tabular-nums hover:bg-accent',
            CHIP_MARK[worst],
          )}
        >
          +{folded.length}
        </button>
      )}
    </>
  );
}
