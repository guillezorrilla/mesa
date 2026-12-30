import { type ReactNode, useState } from 'react';
import {
  Command,
  CommandEmpty,
  CommandInput,
  CommandItem,
  CommandList,
} from '@/components/ui/command';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { UnreadDot } from '@/features/bots/unread/UnreadDot';
import { substringFilter } from '@/lib/text/substringFilter';
import { RailButton } from './RailButton';

/** One thing of the rail: its mark, its name, and what it is doing. */
export type RailItem = {
  id: string;
  mark: ReactNode;
  label: string;
  line?: string;
  unread?: boolean;
  current: boolean;
  open: () => void;
};

/** How many the rail shows of one kind; with the bots and the projects at it, 900px holds the rail. */
const SHOWN = 5;

/** Matches an item's name, never its id. */
const byLabel = (_id: string, search: string, names: string[] = []) =>
  substringFilter(names.join(' '), search);

/** The first few of `items` as squares, and the rest behind +N, a list with a filter. */
export function RailCapped(props: {
  /** What they are, as the +N and its list say it: "projects". */
  kind: string;
  items: readonly RailItem[];
}) {
  const { kind, items } = props;
  const [open, setOpen] = useState(false);
  const rest = items.slice(SHOWN);
  const unread = rest.some((item) => item.unread);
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
              label={`${rest.length} more ${kind}${unread ? ', unread' : ''}`}
              current={rest.some((item) => item.current)}
              className="text-[11px]"
            >
              +{rest.length}
              {unread && <UnreadDot label="Unread" className="absolute top-0.5 right-0.5" />}
            </RailButton>
          </PopoverTrigger>
          <PopoverContent side="right" align="end" aria-label={`More ${kind}`} className="w-64 p-0">
            <Command filter={byLabel}>
              <CommandInput aria-label={`Filter ${kind}`} placeholder={`Filter ${kind}`} />
              <CommandList aria-label={`More ${kind}`}>
                <CommandEmpty>No {kind} match</CommandEmpty>
                {rest.map((item) => (
                  <CommandItem
                    key={item.id}
                    value={item.id}
                    keywords={[item.label]}
                    aria-current={item.current ? 'page' : undefined}
                    className="aria-[current=page]:font-semibold"
                    onSelect={() => {
                      setOpen(false);
                      item.open();
                    }}
                  >
                    <span aria-hidden className="contents">
                      {item.mark}
                    </span>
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
