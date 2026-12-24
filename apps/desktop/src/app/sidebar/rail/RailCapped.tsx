import { type ReactNode, useState } from 'react';
import {
  Command,
  CommandEmpty,
  CommandInput,
  CommandItem,
  CommandList,
} from '@/components/ui/command';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { RailButton } from './RailButton';

/** One thing of the rail: its mark, its name, and what it is doing. */
export type RailItem = {
  id: string;
  mark: ReactNode;
  label: string;
  line?: string;
  current: boolean;
  open: () => void;
};

/** How many the rail shows of one kind; with the bots and the projects at it, 900px holds the rail. */
const SHOWN = 5;

/** The first few of `items` as squares, and the rest behind +N, a list with a filter. */
export function RailCapped(props: {
  /** What they are, as the +N and its list say it: "projects". */
  kind: string;
  items: readonly RailItem[];
}) {
  const { kind, items } = props;
  const [open, setOpen] = useState(false);
  const rest = items.slice(SHOWN);
  return (
    <>
      {items.slice(0, SHOWN).map((item) => (
        <RailButton
          key={item.id}
          data-testid={`rail-${kind}`}
          label={item.line ? `${item.label}: ${item.line}` : item.label}
          current={item.current}
          onClick={item.open}
        >
          {item.mark}
        </RailButton>
      ))}
      {rest.length > 0 && (
        <Popover open={open} onOpenChange={setOpen}>
          <PopoverTrigger asChild>
            <RailButton
              data-testid={`rail-more-${kind}`}
              label={`${rest.length} more ${kind}`}
              className="text-[11px]"
            >
              +{rest.length}
            </RailButton>
          </PopoverTrigger>
          <PopoverContent side="right" align="end" className="w-64 p-0">
            <Command>
              <CommandInput aria-label={`Filter ${kind}`} placeholder={`Filter ${kind}`} />
              <CommandList aria-label={`More ${kind}`}>
                <CommandEmpty>No {kind} match</CommandEmpty>
                {rest.map((item) => (
                  <CommandItem
                    key={item.id}
                    value={item.id}
                    keywords={[item.label]}
                    onSelect={() => {
                      setOpen(false);
                      item.open();
                    }}
                  >
                    {item.mark}
                    <span className="truncate">{item.label}</span>
                    <span className="ml-auto shrink-0 text-muted-foreground text-xs">
                      {item.line}
                    </span>
                  </CommandItem>
                ))}
              </CommandList>
            </Command>
          </PopoverContent>
        </Popover>
      )}
    </>
  );
}
