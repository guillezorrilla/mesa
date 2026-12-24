import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';

/** Tabs as words on a line, the one shown underlined; the caller draws its panel. */
export function TabLine<T extends string>(props: {
  label: string;
  tabs: readonly (readonly [T, ReactNode])[];
  value: T;
  onChange: (tab: T) => void;
  className?: string;
}) {
  return (
    <div role="tablist" aria-label={props.label} className={cn('flex gap-6', props.className)}>
      {props.tabs.map(([tab, text]) => (
        <button
          key={tab}
          type="button"
          role="tab"
          aria-selected={props.value === tab}
          className="-mb-px whitespace-nowrap rounded-t-sm border-b-2 border-transparent pb-2.5 text-muted-foreground text-sm outline-none hover:text-foreground focus-visible:ring-[3px] focus-visible:ring-ring/50 aria-selected:border-foreground aria-selected:font-medium aria-selected:text-foreground"
          onClick={() => props.onChange(tab)}
        >
          {text}
        </button>
      ))}
    </div>
  );
}
