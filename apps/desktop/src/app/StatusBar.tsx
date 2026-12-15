import { LimitChip } from '@/features/usage/LimitChip';
import type { PlanLimits } from '@/features/usage/usePlanLimits';

/**
 * The window's status bar (#1315): 24 px under the sidebar and the workspace, on every screen,
 * with a chip for each agent that has a plan limit reading; one with none shows no chip.
 */
export function StatusBar(props: { limits: PlanLimits; onUsage: () => void }) {
  const agents = (props.limits.agents ?? []).filter((agent) => agent.limits?.length);
  return (
    <footer
      data-testid="status-bar"
      className="flex h-6 shrink-0 items-center gap-1 overflow-hidden border-t bg-background px-2"
    >
      {agents.map((agent) => (
        <LimitChip
          key={agent.agent}
          agent={agent}
          refreshing={props.limits.refreshing}
          onRefresh={() => void props.limits.refreshAll()}
          onUsage={props.onUsage}
        />
      ))}
    </footer>
  );
}
