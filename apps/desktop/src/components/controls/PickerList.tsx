import { Check } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from '@/components/ui/command';
import { substringFilter } from '@/lib/text/substringFilter';
import { type PickerLook, PickerValue } from './PickerValue';

/** One choice: its value, how it reads, and what the search looks in (its name without one). */
export type PickerItem = PickerLook & { value: string; search?: string; disabled?: boolean };
export type PickerGroup = { heading?: string; items: readonly PickerItem[] };

/** cmdk needs each row's value to be its own, and a recent one is in its group too. */
const recentRow = (value: string) => `recent ${value}`;

/** The list a PickerField opens, on the current value. */
export function PickerList(props: {
  placeholder: string;
  value: string;
  groups: readonly PickerGroup[];
  recent: readonly string[];
  onSearch?: ((query: string) => void) | undefined;
  note?: ReactNode;
  onPick: (value: string) => void;
}) {
  const { groups, value } = props;
  const [query, setQuery] = useState('');
  const several = groups.length > 1;
  const recent = props.recent.flatMap((each) => {
    for (const { heading, items } of groups) {
      const item = items.find((one) => one.value === each && !one.disabled);
      // Out of its group, it says which one it is of.
      if (item) return [several && heading ? { ...item, detail: heading } : item];
    }
    return [];
  });
  const isRecent = (item: PickerItem) => recent.some((each) => each.value === item.value);
  const row = (item: PickerItem, id: string) => (
    <CommandItem
      // cmdk reads the keywords once per row, and a model's name comes in after its row does.
      key={`${id} ${item.search ?? item.name}`}
      value={id}
      keywords={[item.search ?? item.name]}
      disabled={item.disabled ?? false}
      aria-checked={item.value === value}
      className="h-7.5 px-2.5 text-[13px]"
      onSelect={() => props.onPick(item.value)}
    >
      <PickerValue {...item} />
      {item.value === value && <Check aria-hidden className="ml-auto size-3.5 text-primary" />}
    </CommandItem>
  );
  return (
    <Command
      label={props.placeholder}
      filter={(_, search, keywords) => substringFilter(keywords?.join(' ') ?? '', search)}
      defaultValue={recent.some((item) => item.value === value) ? recentRow(value) : value}
      className="[&_[cmdk-group-heading]]:text-[11px] [&_[data-slot=command-input-wrapper]]:focus-within:ring-1 [&_[data-slot=command-input-wrapper]]:focus-within:ring-ring [&_[data-slot=command-input-wrapper]]:focus-within:ring-inset [&_[data-slot=command-input-wrapper]]:rounded-t-md"
    >
      <CommandInput
        placeholder={props.placeholder}
        value={query}
        onValueChange={(typed) => {
          setQuery(typed);
          props.onSearch?.(typed);
        }}
        className="text-[13px]"
      />
      <CommandList className="max-h-[min(20rem,calc(var(--radix-popover-content-available-height)-2.5rem))]">
        {!props.note && <CommandEmpty>Nothing matches.</CommandEmpty>}
        {!query && recent.length > 0 && (
          <CommandGroup heading="Recent">
            {recent.map((item) => row(item, recentRow(item.value)))}
          </CommandGroup>
        )}
        {groups.map(({ heading, items }) => {
          // The only group leaves out what Recent lists; one of several stays whole.
          const rows = query || several ? items : items.filter((item) => !isRecent(item));
          return (
            rows.length > 0 && (
              <CommandGroup key={heading ?? ''} heading={heading}>
                {rows.map((item) => row(item, item.value))}
              </CommandGroup>
            )
          );
        })}
      </CommandList>
      {props.note && (
        <p role="status" className="border-t px-2.5 py-2 text-muted-foreground text-xs">
          {props.note}
        </p>
      )}
    </Command>
  );
}
