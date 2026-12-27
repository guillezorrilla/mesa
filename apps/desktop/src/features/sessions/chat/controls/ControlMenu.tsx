import type { ControlChoice } from '@mesa/core/browser';
import { Check, ChevronDown } from 'lucide-react';
import { type KeyboardEvent, type ReactNode, useId, useState } from 'react';
import { Spinner } from '@/components/status/Spinner';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { numberKey } from '@/lib/keyboard/numberKey';
import { cn } from '@/lib/utils';

/**
 * A footer control's menu, as Claude Desktop's model and mode pickers: a quiet trigger that spins
 * while its change waits on the agent, a menu above it whose number keys pick the numbered choices
 * (`numbered`), and the keys back in the composer when it closes (`onReturnFocus`).
 */
export function ControlMenu(props: {
  label: string;
  trigger: ReactNode;
  busy: boolean;
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  numbered: ControlChoice[];
  onPick: (choice: ControlChoice) => void;
  onReturnFocus?: () => void;
  className?: string;
  children: ReactNode;
}) {
  // Its own open state unless the caller holds it (`/model` opens the model menu).
  const description = useId();
  const [own, setOwn] = useState(false);
  const open = props.open ?? own;
  const setOpen = (next: boolean) => {
    setOwn(next);
    props.onOpenChange?.(next);
  };
  const byNumber = (event: KeyboardEvent) => {
    // A submenu's keys bubble here through its portal: its own items have no numbers.
    if ((event.target as Element).closest('[data-slot="dropdown-menu-sub-content"]')) return;
    const at = numberKey(event);
    const choice = at === undefined ? undefined : props.numbered[at];
    if (!choice) return;
    event.preventDefault();
    setOpen(false);
    props.onPick(choice);
  };
  return (
    <DropdownMenu open={open} onOpenChange={setOpen}>
      <DropdownMenuTrigger asChild disabled={props.busy}>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          aria-label={props.label}
          aria-describedby={description}
          aria-busy={props.busy}
          className="h-7 min-w-0 max-w-full gap-1.5 px-2 font-normal text-xs has-[>svg]:px-2"
        >
          <span id={description} className="contents">
            {props.trigger}
          </span>
          {props.busy ? (
            <Spinner className="size-3" />
          ) : (
            <ChevronDown aria-hidden className="size-3" />
          )}
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        side="top"
        align="end"
        sideOffset={8}
        className={cn(
          'max-w-[calc(100vw-1rem)] rounded-xl p-1.5 shadow-lg motion-safe:data-[state=open]:animate-in motion-safe:data-[state=open]:fade-in motion-safe:data-[state=open]:slide-in-from-bottom-1',
          props.className,
        )}
        onKeyDown={byNumber}
        onCloseAutoFocus={(event) => {
          if (!props.onReturnFocus) return;
          event.preventDefault();
          props.onReturnFocus();
        }}
      >
        {props.children}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/**
 * One choice: its name with a Default badge, what it does beneath, a check when it is the current
 * one, and its number key.
 */
export function ControlMenuItem(props: {
  choice: ControlChoice;
  checked: boolean;
  isDefault?: boolean;
  number?: number;
  onSelect: () => void;
}) {
  const { choice } = props;
  return (
    <DropdownMenuItem
      role="menuitemradio"
      aria-checked={props.checked}
      className="items-start gap-3 rounded-lg px-2.5 py-2"
      onSelect={props.onSelect}
    >
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="flex items-center gap-2">
          {choice.label}
          {props.isDefault && (
            <Badge variant="secondary" className="h-5 rounded-md px-1.5 font-normal text-[11px]">
              Default
            </Badge>
          )}
        </span>
        {choice.description && (
          <span className="text-muted-foreground text-xs">{choice.description}</span>
        )}
      </span>
      <Check
        aria-hidden
        className={cn('mt-0.5 size-4 shrink-0 text-primary', !props.checked && 'invisible')}
      />
      {props.number !== undefined && (
        <span className="mt-0.5 w-3 text-right text-muted-foreground text-xs tabular-nums">
          {props.number}
        </span>
      )}
    </DropdownMenuItem>
  );
}
