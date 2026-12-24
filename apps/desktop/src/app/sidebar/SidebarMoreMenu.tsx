import type { ReactNode } from 'react';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import type { SidebarPlace } from './useSidebarPlaces';

/** The sidebar's More menu, opened by its `children`: the places used less often. */
export function SidebarMoreMenu(props: {
  places: readonly SidebarPlace[];
  side: 'top' | 'right';
  children: ReactNode;
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>{props.children}</DropdownMenuTrigger>
      <DropdownMenuContent side={props.side} align="end">
        {props.places.map(({ id, label, icon: Icon, current, open }) => (
          <DropdownMenuItem
            key={id}
            data-testid={`nav-${id}`}
            aria-current={current ? 'page' : undefined}
            className="aria-[current=page]:bg-accent"
            onSelect={open}
          >
            <Icon aria-hidden className="size-4" /> {label}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
