import { Check, ChevronDownIcon } from 'lucide-react';
import type * as React from 'react';
import { Fragment, useEffect, useRef, useState } from 'react';
import { cn } from '@/lib/utils';
import { useOwnWindow } from '@/lib/window/side/SideContext';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from './dropdown-menu';

type Choice = { value: string; label: string; disabled: boolean; group?: string };

const choicesOf = (select: HTMLSelectElement) =>
  [...select.options]
    .filter(({ hidden }) => !hidden)
    .map((option): Choice => {
      const group = option.closest('optgroup');
      return {
        value: option.value,
        label: option.text,
        disabled: option.disabled || Boolean(group?.disabled),
        group: group?.label,
      };
    });

/**
 * A select the form reads as a native one, with the app's own menu in place of the system's: the
 * select keeps the value, the keys and the label; a click, Space or an arrow opens the menu, whose
 * pick changes the select as the person would.
 */
function NativeSelect({
  className,
  size = 'default',
  ...props
}: Omit<React.ComponentProps<'select'>, 'size' | 'multiple'> & {
  size?: 'sm' | 'default';
}) {
  const wrapper = useRef<HTMLDivElement>(null);
  const [choices, setChoices] = useState<Choice[]>();
  const [label, setLabel] = useState<string>();
  const [picked, setPicked] = useState(String(props.value ?? props.defaultValue ?? ''));
  const select = () => wrapper.current?.querySelector('select') ?? undefined;
  const open = () => {
    const from = select();
    if (!from || from.disabled) return;
    from.focus();
    setPicked(from.value);
    setLabel(from.labels[0]?.textContent ?? undefined);
    setChoices(choicesOf(from));
  };
  const pick = (value: string) => {
    const to = select();
    if (!to || to.value === value) return;
    to.value = value;
    to.dispatchEvent(new Event('change', { bubbles: true }));
  };
  return (
    <div
      ref={wrapper}
      className="group/native-select relative w-full has-[select:disabled]:opacity-50"
      data-slot="native-select-wrapper"
    >
      <select
        data-slot="native-select"
        data-size={size}
        className={cn(
          'h-9 w-full min-w-0 appearance-none rounded-md border border-input bg-transparent px-3 pr-9 text-sm shadow-xs transition-[color,box-shadow] outline-none selection:bg-primary selection:text-primary-foreground placeholder:text-muted-foreground disabled:pointer-events-none disabled:cursor-not-allowed data-[size=sm]:h-8 data-[size=sm]:text-xs dark:bg-input/10 dark:enabled:hover:bg-input/20',
          'focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/80',
          'aria-invalid:border-destructive aria-invalid:ring-destructive/20 dark:aria-invalid:ring-destructive/40',
          className,
        )}
        {...props}
        onChange={(event) => {
          setPicked(event.target.value);
          props.onChange?.(event);
        }}
        onMouseDown={(event) => {
          props.onMouseDown?.(event);
          if (event.button !== 0 || event.defaultPrevented) return;
          // Keeps the system's own menu shut.
          event.preventDefault();
          open();
        }}
        // A screen reader's press is a click with no mouse down.
        onClick={(event) => {
          props.onClick?.(event);
          if (!choices) open();
        }}
        onKeyDown={(event) => {
          props.onKeyDown?.(event);
          if (event.metaKey || event.ctrlKey || event.altKey) return;
          // In a command card the arrows move between its rows (CommandCardFrame).
          const keys = 'data-card-control' in props ? [' '] : [' ', 'ArrowDown', 'ArrowUp'];
          if (!keys.includes(event.key)) return;
          event.preventDefault();
          open();
        }}
      />
      <ChevronDownIcon
        className="pointer-events-none absolute top-1/2 right-3.5 size-4 -translate-y-1/2 text-muted-foreground opacity-50 select-none"
        aria-hidden="true"
        data-slot="native-select-icon"
      />
      <DropdownMenu
        open={choices !== undefined}
        onOpenChange={(on) => !on && setChoices(undefined)}
      >
        <DropdownMenuTrigger asChild>
          <span aria-hidden className="pointer-events-none absolute inset-0" />
        </DropdownMenuTrigger>
        <DropdownMenuContent
          align="start"
          aria-label={props['aria-label'] ?? label}
          className="max-h-[min(20rem,var(--radix-dropdown-menu-content-available-height))] min-w-(--radix-dropdown-menu-trigger-width) max-w-sm overflow-y-auto rounded-xl p-1.5"
          // The menu's keys are its own, not those of the form or card around the select.
          onKeyDown={(event) => event.stopPropagation()}
          onCloseAutoFocus={(event) => {
            event.preventDefault();
            select()?.focus();
          }}
        >
          <Choices choices={choices ?? []} picked={picked} onPick={pick} />
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}

/** The menu's rows, under their groups, the picked one checked and focused first. */
function Choices(props: {
  choices: readonly Choice[];
  picked: string;
  onPick: (value: string) => void;
}) {
  const { choices, picked } = props;
  const current = useRef<HTMLDivElement>(null);
  const own = useOwnWindow();
  useEffect(() => {
    // After the menu has taken the focus itself.
    const frame = own.requestAnimationFrame(() => current.current?.focus());
    return () => own.cancelAnimationFrame(frame);
  }, [own]);
  return choices.map(({ value, label, disabled, group }, index) => {
    const starts = group !== choices[index - 1]?.group;
    return (
      <Fragment key={`${group ?? ''} ${value}`}>
        {starts && index > 0 && <DropdownMenuSeparator className="-mx-1.5" />}
        {starts && group && <DropdownMenuLabel className="px-2.5">{group}</DropdownMenuLabel>}
        <DropdownMenuItem
          ref={value === picked ? current : undefined}
          role="menuitemradio"
          aria-checked={value === picked}
          disabled={disabled}
          className="gap-2.5 rounded-lg px-2.5 text-[13px] [&_svg]:size-4"
          onSelect={() => props.onPick(value)}
        >
          <span className="min-w-0 flex-1 truncate">{label}</span>
          <Check
            aria-hidden
            className={cn('shrink-0 text-primary', value !== picked && 'invisible')}
          />
        </DropdownMenuItem>
      </Fragment>
    );
  });
}

function NativeSelectOption({ className, ...props }: React.ComponentProps<'option'>) {
  return (
    <option
      data-slot="native-select-option"
      className={cn('bg-[Canvas] text-[CanvasText]', className)}
      {...props}
    />
  );
}

function NativeSelectOptGroup({ className, ...props }: React.ComponentProps<'optgroup'>) {
  return (
    <optgroup
      data-slot="native-select-optgroup"
      className={cn('bg-[Canvas] text-[CanvasText]', className)}
      {...props}
    />
  );
}

export { NativeSelect, NativeSelectOptGroup, NativeSelectOption };
