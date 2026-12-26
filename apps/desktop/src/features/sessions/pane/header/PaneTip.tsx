import type { ReactNode } from 'react';
import { Kbd } from '@/components/text/Kbd';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';

/** What a button of the side pane is or does, with its key, while the pointer is on it. */
export function PaneTip(props: {
  text: string;
  shortcut?: string;
  /** At the row's far end, where it would leave the window. */
  end?: boolean;
  children: ReactNode;
}) {
  return (
    <Tooltip>
      {/* Not for the keyboard's focus: an open tooltip takes the Escape that leaves the pane. */}
      <TooltipTrigger asChild onFocus={(event) => event.preventDefault()}>
        {props.children}
      </TooltipTrigger>
      <TooltipContent
        side="bottom"
        // Over the column alone: the Browser's native view beside it would hide the rest.
        align={props.end ? 'end' : 'start'}
        className="flex max-w-none items-center gap-2"
      >
        {props.text}
        {props.shortcut && <Kbd shortcut={props.shortcut} />}
      </TooltipContent>
    </Tooltip>
  );
}
