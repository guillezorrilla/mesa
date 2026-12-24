import type { ProjectSort } from '@mesa/core';
import { ArrowUpDown, Check } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';

const OPTIONS: readonly [ProjectSort, string][] = [
  ['name', 'Name'],
  ['recent', 'Recent'],
  ['last-session', 'Last session'],
  ['active-sessions', 'Active sessions'],
  ['most-visited', 'Most visited'],
];

/** The order of the sidebar's projects, under the pinned and busy ones. */
export function ProjectSortMenu(props: { sort: ProjectSort; onSort: (sort: ProjectSort) => void }) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <IconButton
          label="Sort projects"
          icon={ArrowUpDown}
          size="icon-xs"
          data-testid="project-sort"
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        {OPTIONS.map(([value, label]) => (
          <DropdownMenuItem
            key={value}
            role="menuitemradio"
            aria-checked={props.sort === value}
            onSelect={() => props.onSort(value)}
          >
            <Check aria-hidden className={props.sort === value ? 'size-4' : 'size-4 invisible'} />{' '}
            {label}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
