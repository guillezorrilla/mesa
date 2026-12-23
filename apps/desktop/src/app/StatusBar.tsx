import type { Config } from '@mesa/core';
import { useRef, useState } from 'react';
import { Popover, PopoverAnchor, PopoverContent } from '@/components/ui/popover';
import type { PlanLimits } from '@/features/usage/limits/usePlanLimits';
import { LimitChips } from '@/features/usage/statusBar/LimitChips';
import { LimitRoster } from '@/features/usage/statusBar/LimitRoster';
import { useElementWidth } from '@/lib/window/useElementSize';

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
  // The chip the popover opened from, which gets the focus back on Escape; none once the person
  // left for Usage or for another place.
  const opener = useRef<HTMLElement>(null);
  // It has the focus back, which must not open its details over what it just closed.
  const [returned, setReturned] = useState(false);
  const refresh = () => void limits.refreshAll();
  const usage = () => {
    opener.current = null;
    setOpen(false);
    props.onUsage();
  };
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverAnchor asChild>
        {/* biome-ignore lint/a11y/noStaticElementInteractions: it only watches its chips' focus and pointer. */}
        <footer
          ref={bar}
          data-testid="status-bar"
          className="flex h-6 shrink-0 items-center gap-2 overflow-hidden border-t bg-sidebar px-2"
          onBlur={() => setReturned(false)}
          onPointerOver={() => setReturned(false)}
        >
          <LimitChips
            agents={limits.agents ?? []}
            appearance={appearance}
            width={width}
            refreshing={limits.refreshing}
            rosterOpen={open || returned}
            onRoster={(from) => {
              opener.current = from;
              setOpen(true);
            }}
            onRefresh={refresh}
            onUsage={usage}
          />
        </footer>
      </PopoverAnchor>
      <PopoverContent
        side="top"
        align="start"
        className="w-[26rem] max-w-[calc(100vw-1rem)] p-0"
        onInteractOutside={() => {
          opener.current = null;
        }}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          if (!opener.current) return;
          setReturned(true);
          opener.current.focus();
          opener.current = null;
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
