import { Check, ChevronDown, Search } from 'lucide-react';
import type { ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { GROUPINGS, type Grouping } from '@/features/tickets/list/groupTickets';

/** A filter that is on or off. */
function Toggle(props: {
  on: boolean;
  disabled?: boolean;
  title?: string | undefined;
  onChange: (on: boolean) => void;
  children: ReactNode;
}) {
  return (
    <Button
      variant="outline"
      size="sm"
      aria-pressed={props.on}
      disabled={props.disabled}
      title={props.title}
      className="font-normal text-muted-foreground aria-pressed:border-ring aria-pressed:bg-accent aria-pressed:text-foreground"
      onClick={() => props.onChange(!props.on)}
    >
      {props.children}
    </Button>
  );
}

/** Tasks' second row: the saved views, the two toggles, what the list groups by, its count and the search. */
export function TasksBar(props: {
  views: ReactNode;
  withSession: boolean;
  onWithSession: (on: boolean) => void;
  mine: boolean;
  onMine: (on: boolean) => void;
  /** A saved view says whose tickets it lists. */
  mineFixed: boolean;
  grouping: Grouping;
  onGrouping: (grouping: Grouping) => void;
  count: string;
  query: string;
  onQuery: (query: string) => void;
}) {
  return (
    <div className="flex flex-wrap items-center gap-2 px-5 pb-3">
      {props.views}
      <Toggle on={props.withSession} onChange={props.onWithSession}>
        <span aria-hidden className="size-1.5 rounded-full bg-state-working" />
        Has a session
      </Toggle>
      <Toggle
        on={props.mine && !props.mineFixed}
        disabled={props.mineFixed}
        title={props.mineFixed ? 'The saved view says whose tickets it lists' : undefined}
        onChange={props.onMine}
      >
        Assigned to me
      </Toggle>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            variant="ghost"
            size="sm"
            className="font-normal text-muted-foreground"
            data-testid="group-by"
          >
            Group: {GROUPINGS[props.grouping]}
            <ChevronDown aria-hidden />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start">
          {(Object.keys(GROUPINGS) as Grouping[]).map((grouping) => (
            <DropdownMenuItem
              key={grouping}
              role="menuitemradio"
              aria-checked={grouping === props.grouping}
              onSelect={() => props.onGrouping(grouping)}
            >
              {GROUPINGS[grouping]}
              {grouping === props.grouping && (
                <Check aria-hidden className="ml-auto size-4 text-primary" />
              )}
            </DropdownMenuItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
      <span
        role="status"
        aria-label="Tickets listed"
        className="font-mono text-muted-foreground text-xs"
      >
        {props.count}
      </span>
      <label
        htmlFor="tasks-search"
        className="ml-auto flex h-8 min-w-48 max-w-96 flex-1 items-center gap-2 rounded-md border bg-background px-2.5 focus-within:border-ring focus-within:ring-[3px] focus-within:ring-ring/50"
      >
        <Search aria-hidden className="size-3.5 text-muted-foreground" />
        <input
          id="tasks-search"
          type="search"
          aria-label="Search tickets"
          placeholder="Search by title or key"
          value={props.query}
          onChange={(event) => props.onQuery(event.currentTarget.value)}
          className="w-full bg-transparent text-[13px] outline-none"
        />
      </label>
    </div>
  );
}
