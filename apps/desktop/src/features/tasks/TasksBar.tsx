import { ChevronDown, Search } from 'lucide-react';
import type { ReactNode } from 'react';
import { ChoiceMenuItem } from '@/components/controls/ChoiceMenuItem';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { AS_TYPED } from '@/components/ui/asTyped';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { GROUPINGS, type Grouping } from './list/groupTickets';
import { LAYOUTS, type Layout } from './scope/useTasksFilter';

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
      variant="ghost"
      size="sm"
      aria-pressed={props.on}
      disabled={props.disabled}
      title={props.title}
      className="font-normal text-muted-foreground aria-pressed:bg-accent aria-pressed:text-foreground"
      onClick={() => props.onChange(!props.on)}
    >
      {props.children}
    </Button>
  );
}

/** Tasks' second row: the saved views, the two toggles, list or board, what it groups by, its count and the search. */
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
  layout: Layout;
  onLayout: (layout: Layout) => void;
  count: string;
  query: string;
  onQuery: (query: string) => void;
}) {
  return (
    <div className="flex flex-wrap items-center gap-1 px-3 py-2">
      {props.views}
      <Toggle on={props.withSession} onChange={props.onWithSession}>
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
      <SegmentedControl
        label="Layout"
        className="mr-1 ml-1"
        options={Object.entries(LAYOUTS) as [Layout, string][]}
        value={props.layout}
        onChange={props.onLayout}
      />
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
            <ChoiceMenuItem
              key={grouping}
              checked={grouping === props.grouping}
              onSelect={() => props.onGrouping(grouping)}
            >
              {GROUPINGS[grouping]}
            </ChoiceMenuItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
      <span
        role="status"
        aria-label="Tickets listed"
        className="px-2 text-muted-foreground text-xs tabular-nums"
      >
        {props.count}
      </span>
      <label
        htmlFor="tasks-search"
        className="mr-2 ml-auto flex h-8 min-w-48 max-w-72 flex-1 items-center gap-2 rounded-md border bg-background px-2.5 focus-within:border-ring focus-within:ring-[3px] focus-within:ring-ring/50"
      >
        <Search aria-hidden className="size-3.5 text-muted-foreground" />
        <input
          {...AS_TYPED}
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
