import type { ReactNode } from 'react';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';

/** A menu open at a point of the window, for what is drawn and has no element to hang one on. */
export function PointMenu(props: {
  at: { x: number; y: number };
  onClose: () => void;
  /** Once it has closed and left the keyboard nowhere. */
  onClosed: () => void;
  children: ReactNode;
}) {
  const { x, y } = props.at;
  return (
    <DropdownMenu open onOpenChange={(open) => !open && props.onClose()}>
      <DropdownMenuTrigger asChild>
        <span
          aria-hidden
          className="pointer-events-none fixed size-0"
          style={{ left: x, top: y }}
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="start"
        collisionPadding={8}
        className="min-w-52"
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          // Not from what opened while it closed, such as Quick Open by its keys.
          const held = document.activeElement;
          if (!held || held === document.body) props.onClosed();
        }}
      >
        {props.children}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
