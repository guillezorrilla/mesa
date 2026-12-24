import type { ProjectRow } from '@mesa/core';
import type { ReactNode } from 'react';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import type { useAct } from '@/lib/calls/useAct';
import { cn } from '@/lib/utils';
import { ProjectActionDialog } from './ProjectActionDialog';
import { useProjectActions } from './useProjectActions';

/** A project's actions menu, opened by its `children` (useProjectActions). */
export function ProjectActionsMenu(props: {
  project: ProjectRow;
  /** One action at a time, shared with the caller's other actions. */
  acting: boolean;
  act: ReturnType<typeof useAct>['act'];
  onChanged: () => void;
  onUnregistered: () => void;
  /** Starts a plain terminal session in it, where the menu offers that. */
  onTerminal?: () => void;
  /** The button that opens it. */
  children: ReactNode;
}) {
  const menu = useProjectActions(props);
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>{props.children}</DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          {menu.places.map((place) => (
            <DropdownMenuItem key={place.label} disabled={place.disabled} onSelect={place.onSelect}>
              {place.icon && <place.icon aria-hidden className="size-4" />}
              {place.label}
            </DropdownMenuItem>
          ))}
          {menu.places.length > 0 && <DropdownMenuSeparator />}
          {menu.actions.map((action) => (
            <DropdownMenuItem
              key={action.label}
              className={cn(action.destructive && 'text-destructive focus:text-destructive')}
              disabled={action.disabled}
              onSelect={action.onSelect}
            >
              {action.icon && <action.icon aria-hidden className="size-4" />}
              {action.label}
            </DropdownMenuItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
      <ProjectActionDialog project={props.project} actions={menu} />
    </>
  );
}
