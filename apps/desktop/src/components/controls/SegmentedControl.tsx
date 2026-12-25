import { RadioGroup } from 'radix-ui';
import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';

/** The picked one is raised off the track: a card in the light theme, a lighter step in the dark. */
const ITEM = cn(
  'inline-flex h-full items-center justify-center gap-1.5 whitespace-nowrap rounded-md px-2.5 py-1 font-medium text-[13px] text-muted-foreground leading-4 outline-none transition-colors',
  'hover:text-foreground not-data-[state=checked]:hover:bg-foreground/5 focus-visible:ring-[3px] focus-visible:ring-ring/80',
  'data-[state=checked]:bg-card data-[state=checked]:text-foreground data-[state=checked]:shadow-[0_1px_2px_rgb(0_0_0/0.1),0_0_0_1px_var(--border)]',
  'dark:data-[state=checked]:bg-picked dark:data-[state=checked]:shadow-xs',
  '[&>svg]:size-3.5 [&>svg]:shrink-0 [&>svg]:opacity-80',
);

/**
 * A compact choice of one value among a few: a radio group drawn as joined segments, so arrows
 * move it. Controlled with `value`, or left to itself with `defaultValue` and sent as the form's
 * `name`. An option's icon goes before its words, as they are given.
 */
export function SegmentedControl<T extends string | number>(props: {
  label: string;
  options: readonly (readonly [T, ReactNode])[];
  value?: T;
  defaultValue?: T;
  onChange?: (value: T) => void;
  name?: string;
  /** Stretches it to its container, each option an equal share, as tall as a select. */
  wide?: boolean;
  disabled?: boolean;
  className?: string;
}) {
  const key = (value: T | undefined) => (value === undefined ? undefined : String(value));
  return (
    <RadioGroup.Root
      aria-label={props.label}
      name={props.name}
      disabled={props.disabled}
      value={key(props.value)}
      defaultValue={key(props.defaultValue)}
      onValueChange={(picked) => {
        const option = props.options.find(([value]) => String(value) === picked);
        if (option) props.onChange?.(option[0]);
      }}
      className={cn(
        'flex items-center gap-0.5 rounded-lg bg-track p-[3px] inset-ring inset-ring-border',
        props.wide && 'h-9 [&>button]:flex-1',
        props.className,
      )}
    >
      {props.options.map(([value, text]) => (
        <RadioGroup.Item key={String(value)} value={String(value)} className={ITEM}>
          {text}
        </RadioGroup.Item>
      ))}
    </RadioGroup.Root>
  );
}
