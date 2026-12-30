import { type ReactNode, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { ToastProvider } from '@/components/status/Toast';
import { moveInto } from '@/lib/window/side/moveInto';
import { SideContext } from '@/lib/window/side/SideContext';

/**
 * Draws `children` in place, or filling `window` when given (a joined one, joinWindow). The same
 * elements move there and back, so what is typed, open or under way in them goes on. It stays
 * mounted around a hidden screen, so they leave a closing window all the same; `shown` is whether
 * its dialogs show.
 */
export function SideWindow({
  window: side,
  shown,
  layerClassName = '',
  children,
}: {
  window?: Window;
  shown: boolean;
  /** The portal layer lives outside the pane and needs its own theme scope. */
  layerClassName?: string;
  children: ReactNode;
}) {
  const [pane] = useState(() => document.createElement('div'));
  const [layer] = useState(() => document.createElement('div'));
  const place = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const parent = side?.document.body ?? place.current;
    pane.setAttribute('class', side ? 'fixed inset-0' : 'contents');
    if (parent) moveInto(pane, parent);
    moveInto(layer, side?.document.body ?? document.body);
  }, [side, pane, layer]);
  useLayoutEffect(() => {
    layer.className = layerClassName;
    layer.toggleAttribute('hidden', !shown);
  }, [layer, layerClassName, shown]);
  useLayoutEffect(() => () => layer.remove(), [layer]);
  return (
    <div ref={place} className="contents">
      {createPortal(
        <SideContext value={{ window: side, layer }}>
          <ToastProvider apart={!!side}>{children}</ToastProvider>
        </SideContext>,
        pane,
      )}
    </div>
  );
}
