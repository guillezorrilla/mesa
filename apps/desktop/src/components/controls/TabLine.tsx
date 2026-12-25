import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';

const LOOK = {
  line: '-mb-px rounded-t-sm border-b-2 border-transparent pb-2.5 aria-selected:border-foreground aria-selected:font-medium',
  pill: 'h-8 rounded-md px-3 aria-selected:bg-accent',
};

/**
 * Tabs as words on a line, the one shown underlined, or as a `pill` where no line runs under them;
 * the caller draws its panel.
 */
export function TabLine<T extends string>(props: {
  label: string;
  tabs: readonly (readonly [T, ReactNode])[];
  value: T;
  onChange: (tab: T) => void;
  look?: keyof typeof LOOK;
  className?: string;
}) {
  const { look = 'line' } = props;
  return (
    <div
      role="tablist"
      aria-label={props.label}
      className={cn('flex', look === 'line' ? 'gap-6' : 'gap-1', props.className)}
    >
      {props.tabs.map(([tab, text]) => (
        <button
          key={tab}
          type="button"
          role="tab"
          aria-selected={props.value === tab}
          className={cn(
            'whitespace-nowrap text-muted-foreground text-sm outline-none hover:text-foreground focus-visible:ring-[3px] focus-visible:ring-ring/50 aria-selected:text-foreground',
            LOOK[look],
          )}
          onClick={() => props.onChange(tab)}
        >
          {text}
        </button>
      ))}
    </div>
  );
}
