import { useEffect, useRef } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import type { SidePanel } from './panelTypes';

/** A panel kept mounted for a session, shown or hidden. */
type MountedPanel = { session: string; panel: SidePanel };

/**
 * Tells each panel that is no longer `mounted` that it closed: the pane closed, its session gone,
 * or the screen gone. The pane says it, as React runs no cleanup for a panel unmounted while
 * hidden, so the panel itself cannot.
 */
export function useClosedPanels(mounted: readonly MountedPanel[]) {
  const platform = usePlatform();
  const last = useRef<readonly MountedPanel[]>([]);
  useEffect(() => {
    for (const was of last.current)
      if (!mounted.some((each) => each.session === was.session && each.panel === was.panel))
        was.panel.closed?.(was.session, platform);
    last.current = mounted;
  });
  useEffect(
    () => () => {
      for (const was of last.current) was.panel.closed?.(was.session, platform);
    },
    [platform],
  );
}
