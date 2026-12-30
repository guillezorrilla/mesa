import { type ReactNode, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { ToastProvider } from '@/components/status/Toast';
import { moveInto } from '@/lib/window/side/moveInto';
import { SideContext } from '@/lib/window/side/SideContext';

/**
 * Draws `children` in place, or filling `window` when given (a joined one, joinWindow). The same
 * elements move there and back, so what is typed, open or under way in them goes on.
 */
export function SideWindow({ window: side, children }: { window?: Window; children: ReactNode }) {
  const [pane] = useState(() => document.createElement('div'));
  const [layer] = useState(() => document.createElement('div'));
  const place = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const parent = side?.document.body ?? place.current;
    pane.setAttribute('class', side ? 'fixed inset-0' : 'h-full');
    if (parent) moveInto(pane, parent);
    moveInto(layer, side?.document.body ?? document.body);
  }, [side, pane, layer]);
  useLayoutEffect(() => () => layer.remove(), [layer]);
  return (
    <div ref={place} className="h-full">
      {createPortal(
        <SideContext value={{ window: side, layer }}>
          <ToastProvider apart={!!side}>{children}</ToastProvider>
        </SideContext>,
        pane,
      )}
    </div>
  );
}
