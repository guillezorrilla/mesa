import type { Config } from '@mesa/core';
import { useRef, useState } from 'react';
import { Popover, PopoverAnchor, PopoverContent } from '@/components/ui/popover';
import { LimitChips } from '@/features/usage/LimitChips';
import { LimitRoster } from '@/features/usage/LimitRoster';
import type { PlanLimits } from '@/features/usage/usePlanLimits';
import { useElementWidth } from '@/lib/useElementWidth';

/**
 * The window's status bar (#1315): 24 px under the sidebar and the workspace, on every screen,
 * with a chip for each agent that has a plan limit reading (LimitChips). A click on a chip or +N
 * opens the Usage popover, whose Detailed/Compact and % used/% left are the bar's own settings.
 */
export function StatusBar(props: {
  limits: PlanLimits;
  appearance: Config['appearance'];
  onSave: (path: string, value: unknown) => void;
  onUsage: () => void;
}) {
  const { limits, appearance } = props;
  const bar = useRef<HTMLElement>(null);
  const width = useElementWidth(bar, window.innerWidth);
  const [open, setOpen] = useState(false);
  // Leaving for Usage: focus must not return to the chip, where it would open its details over Usage.
  const leaving = useRef(false);
  const refresh = () => void limits.refreshAll();
  const usage = () => {
    leaving.current = true;
    setOpen(false);
    props.onUsage();
  };
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverAnchor asChild>
        <footer
          ref={bar}
          data-testid="status-bar"
          className="flex h-6 shrink-0 items-center gap-1 overflow-hidden border-t bg-background px-2"
        >
          <LimitChips
            agents={limits.agents ?? []}
            appearance={appearance}
            width={width}
            refreshing={limits.refreshing}
            rosterOpen={open}
            onRoster={() => setOpen(true)}
            onRefresh={refresh}
            onUsage={usage}
          />
        </footer>
      </PopoverAnchor>
      <PopoverContent
        side="top"
        align="start"
        className="w-[26rem] max-w-[calc(100vw-1rem)] p-0"
        onCloseAutoFocus={(event) => {
          if (leaving.current) event.preventDefault();
          leaving.current = false;
        }}
      >
        <LimitRoster
          agents={limits.agents ?? []}
          layout={appearance.statusBarLayout}
          shown={appearance.statusBarPercent}
          onLayout={(layout) => props.onSave('appearance.statusBarLayout', layout)}
          onShown={(shown) => props.onSave('appearance.statusBarPercent', shown)}
          refreshing={limits.refreshing}
          onRefresh={refresh}
          onUsage={usage}
          onChanged={() => void limits.reload()}
        />
      </PopoverContent>
    </Popover>
  );
}
