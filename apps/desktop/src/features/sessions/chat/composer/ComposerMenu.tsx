import type { ReactNode } from 'react';
import { Command, CommandGroup, CommandItem, CommandList } from '@/components/ui/command';
import { cn } from '@/lib/utils';

/**
 * A menu above the composer. The textarea keeps focus, so the caller moves `active` with the arrow
 * keys (useMenuKeys); cmdk only draws the list, its own filtering off.
 */
export function ComposerMenu<T>(props: {
  label: string;
  className?: string;
  groups: readonly { label: string; items: readonly T[] }[];
  active: T | undefined;
  keyOf: (item: T) => string;
  disabled?: (item: T) => boolean;
  onPick: (item: T) => void;
  children: (item: T) => ReactNode;
}) {
  const { keyOf } = props;
  if (!props.groups.length) return null;
  return (
    <Command
      shouldFilter={false}
      value={props.active ? keyOf(props.active) : ''}
      className={cn(
        'absolute bottom-full left-0 z-20 mb-2 h-auto max-h-[min(16rem,40vh)] w-full max-w-lg rounded-xl border shadow-lg motion-safe:animate-in motion-safe:fade-in motion-safe:slide-in-from-bottom-1',
        props.className,
      )}
      aria-label={props.label}
    >
      <CommandList className="max-h-none">
        {props.groups.map((group) => (
          <CommandGroup key={group.label} heading={group.label}>
            {group.items.map((item) => (
              <CommandItem
                key={keyOf(item)}
                value={keyOf(item)}
                disabled={props.disabled?.(item)}
                // Keep the textarea focused through the click.
                onMouseDown={(e) => e.preventDefault()}
                onSelect={() => props.onPick(item)}
              >
                {props.children(item)}
              </CommandItem>
            ))}
          </CommandGroup>
        ))}
      </CommandList>
    </Command>
  );
}
