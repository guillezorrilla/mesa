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
  /** Once it has closed, for the keyboard to go somewhere. */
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
        className="min-w-52"
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          props.onClosed();
        }}
      >
        {props.children}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
