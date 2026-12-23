import type { Config } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import { usePlanLimits } from '@/features/usage/limits/usePlanLimits';
import { LimitChips } from '@/features/usage/statusBar/LimitChips';

/** The status bar's chips as `appearance` draws them now, or that there is no reading to draw. */
export function StatusBarPreview(props: { appearance: Config['appearance'] }) {
  const limits = usePlanLimits();
  const read = limits.agents?.some((agent) => agent.limits?.length);
  return (
    <div
      data-testid="status-bar-preview"
      className="flex h-7 items-center gap-1 overflow-x-auto rounded-md border bg-background px-2"
    >
      {read ? (
        <LimitChips
          agents={limits.agents ?? []}
          appearance={props.appearance}
          // The chosen layout as drawn on a wide window; the strip scrolls rather than refits.
          width={Number.POSITIVE_INFINITY}
          refreshing={limits.refreshing}
          rosterOpen={false}
          onRoster={() => {}}
          onRefresh={() => void limits.refreshAll()}
          onUsage={() => {}}
        />
      ) : (
        <Muted size="xs">No plan limit readings yet</Muted>
      )}
    </div>
  );
}
