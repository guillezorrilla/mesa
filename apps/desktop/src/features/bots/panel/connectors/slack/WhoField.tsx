import type { SlackPerson } from '@mesa/core';
import { Check } from 'lucide-react';
import { useState } from 'react';
import { Muted } from '@/components/Muted';
import { Button } from '@/components/ui/button';
import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from '@/components/ui/command';
import { Input } from '@/components/ui/input';
import { substringFilter } from '@/lib/substringFilter';
import { cn } from '@/lib/utils';
import { SetupClicks } from './SetupClicks';

const MEMBER_ID = /^[UW][A-Z0-9]{2,29}$/;

/** Who the person is in Slack: picked by name, or by member id when they are not listed. */
export function WhoField(props: {
  /** The workspace's people; undefined while they load, empty when Slack gave none. */
  people: readonly SlackPerson[] | undefined;
  me: string;
  disabled: boolean;
  onPick: (me: string) => void;
}) {
  const { people, me } = props;
  const [typed, setTyped] = useState(me);
  const [byHand, setByHand] = useState(false);
  const good = MEMBER_ID.test(typed.trim());
  if (!people) return <Muted role="status">Reading who is in your workspace...</Muted>;
  const named = people.map(({ id, name }) => ({ id, name: name ?? id }));
  // The list searches by name, so two people of one name are told apart by their ids.
  const items = named.map(({ id, name }) => ({
    value: id,
    name: named.filter((each) => each.name === name).length > 1 ? `${name} (${id})` : name,
  }));
  if (people.length > 0 && !byHand)
    return (
      <>
        <Command filter={substringFilter} label="You in Slack" className="h-auto rounded-md border">
          <CommandInput placeholder="Find your name" disabled={props.disabled} />
          <CommandList className="max-h-44">
            <CommandEmpty>No one by that name</CommandEmpty>
            <CommandGroup>
              {items.map((item) => (
                <CommandItem
                  key={item.value}
                  value={item.name}
                  onSelect={() => props.onPick(item.value)}
                >
                  <Check aria-hidden className={cn(item.value !== me && 'invisible')} />
                  <span className="truncate">{item.name}</span>
                </CommandItem>
              ))}
            </CommandGroup>
          </CommandList>
        </Command>
        <Button type="button" size="xs" variant="ghost" onClick={() => setByHand(true)}>
          I am not listed
        </Button>
      </>
    );
  return (
    <>
      <SetupClicks>
        <li>
          In Slack, click your picture, then <b>Profile</b>
        </li>
        <li>
          Press the three dots, then <b>Copy member ID</b>
        </li>
      </SetupClicks>
      <div className="flex gap-2">
        <Input
          aria-label="Your member id"
          placeholder="U..."
          autoComplete="off"
          spellCheck={false}
          value={typed}
          disabled={props.disabled}
          onChange={({ target }) => setTyped(target.value)}
          onKeyDown={(event) => {
            if (event.key !== 'Enter') return;
            event.preventDefault();
            if (good) props.onPick(typed.trim());
          }}
        />
        <Button
          type="button"
          variant="outline"
          disabled={props.disabled || !good}
          onClick={() => props.onPick(typed.trim())}
        >
          Next
        </Button>
      </div>
    </>
  );
}
