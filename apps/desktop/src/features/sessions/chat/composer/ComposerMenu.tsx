import type { ReactNode } from 'react';
import { Command, CommandGroup, CommandItem, CommandList } from '@/components/ui/command';

/**
 * A menu above the composer. The textarea keeps focus, so the caller moves `active` with the arrow
 * keys (useMenuKeys); cmdk only draws the list, its own filtering off.
 */
export function ComposerMenu<T>(props: {
  label: string;
  groups: readonly { label: string; items: readonly T[] }[];
  active: T | undefined;
  keyOf: (item: T) => string;
  onPick: (item: T) => void;
  children: (item: T) => ReactNode;
}) {
  const { keyOf } = props;
  return (
    <Command
      shouldFilter={false}
      value={props.active ? keyOf(props.active) : ''}
      className="max-h-[min(16rem,40vh)] rounded-xl border shadow-lg motion-safe:animate-in motion-safe:fade-in motion-safe:slide-in-from-bottom-1"
      aria-label={props.label}
    >
      <CommandList>
        {props.groups.map((group) => (
          <CommandGroup key={group.label} heading={group.label}>
            {group.items.map((item) => (
              <CommandItem
                key={keyOf(item)}
                value={keyOf(item)}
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
