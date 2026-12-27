import { ChevronsUpDown } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { Kbd } from '@/components/text/Kbd';
import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { cn } from '@/lib/utils';
import { type PickerGroup, PickerList } from './PickerList';
import { type PickerLook, PickerValue } from './PickerValue';

/** What a field built on a PickerField passes on to it. */
export type PickerRow = {
  id?: string;
  /** Framed like an input, for a form whose own label names it: `label` is then only spoken. */
  framed?: boolean;
  /** As low as the small buttons beside it, for a toolbar. */
  compact?: boolean;
  disabled?: boolean;
  /** The key its parent opens it with, shown as a hint; the parent listens for it. */
  hotkey?: string;
  /** Given, the parent holds whether it is open. */
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
};

/**
 * A row that names a value and opens a searchable list to pick another: Recent first, then the
 * groups, the current one checked. Esc closes the list alone, also inside a dialog.
 */
export function PickerField(
  props: PickerRow & {
    label: string;
    /** The current value as the row shows it, which may be one the list no longer has. */
    shown: PickerLook;
    value: string;
    /** The search box's placeholder. */
    placeholder: string;
    groups: readonly PickerGroup[];
    /** Values picked lately, newest first; those no group has are left out. */
    recent?: readonly string[];
    /** Hears the search, for a list its source searches; empty again once it closes. */
    onSearch?: (query: string) => void;
    /** Under the list: that it is still being read, why it is not, or that there is more. */
    note?: ReactNode;
    /** Actions that stay visible when search has no matches. */
    footer?: ReactNode;
    onPick: (value: string) => void;
  },
) {
  const { label, shown, framed } = props;
  const [own, setOwn] = useState(false);
  const setOpen = (open: boolean) => {
    setOwn(open);
    if (!open) props.onSearch?.('');
    props.onOpenChange?.(open);
  };
  const words = [shown.name, shown.detail, shown.tag && `(${shown.tag})`].filter(Boolean).join(' ');
  return (
    // Modal, so its list scrolls with the wheel inside the dialog that holds it.
    <Popover modal open={props.open ?? own} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
          id={props.id}
          type="button"
          variant={framed ? 'outline' : 'ghost'}
          disabled={props.disabled}
          // The value it shows is part of what a screen reader says.
          aria-label={`${label}: ${words}`}
          aria-keyshortcuts={props.hotkey}
          title={words}
          className={cn(
            'w-full min-w-0 justify-start border-input gap-2.5 font-normal text-[13px] aria-expanded:bg-accent',
            props.compact && 'h-8',
            framed ? 'px-3' : 'px-2 has-[>svg]:px-2',
          )}
        >
          {!framed && (
            <span className="w-16 shrink-0 text-left text-muted-foreground text-xs">{label}</span>
          )}
          <PickerValue {...shown} />
          <span className="ml-auto flex shrink-0 items-center gap-2">
            {props.hotkey && <Kbd>{props.hotkey}</Kbd>}
            <ChevronsUpDown aria-hidden className="size-3.5 text-muted-foreground" />
          </span>
        </Button>
      </PopoverTrigger>
      <PopoverContent
        align="start"
        // Under the value, past the label.
        alignOffset={framed ? 0 : 74}
        aria-label={label}
        className={cn(
          'overflow-hidden p-0',
          framed ? 'w-[max(18.75rem,var(--radix-popover-trigger-width))]' : 'w-75',
        )}
        // React bubbles keys out of the portal: typing here must not press the parent's hotkeys.
        onKeyDown={(event) => event.stopPropagation()}
      >
        <PickerList
          placeholder={props.placeholder}
          value={props.value}
          groups={props.groups}
          recent={props.recent ?? []}
          onSearch={props.onSearch}
          note={props.note}
          onPick={(value) => {
            props.onPick(value);
            setOpen(false);
          }}
        />
        {props.footer}
      </PopoverContent>
    </Popover>
  );
}
