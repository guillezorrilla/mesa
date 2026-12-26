import { createContext, type ReactNode, use } from 'react';
import { createPortal } from 'react-dom';

/** Where a file area's header takes the controls of the file it shows; undefined where there is none. */
export const HeaderSlotContext = createContext<HTMLElement | null | undefined>(undefined);

/** A viewer's controls, in the header line of its file area, or in a bar of its own elsewhere. */
export function HeaderControls({ children }: { children: ReactNode }) {
  const slot = use(HeaderSlotContext);
  if (slot === undefined)
    return (
      <div className="@container flex shrink-0 items-center justify-end gap-0.5 border-b px-3 py-1">
        {children}
      </div>
    );
  return slot && createPortal(children, slot);
}
