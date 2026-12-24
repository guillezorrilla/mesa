import type { ProjectRow } from '@mesa/core';
import type { ReactNode } from 'react';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import type { useAct } from '@/lib/calls/useAct';
import { cn } from '@/lib/utils';
import { ProjectActionDialog } from './ProjectActionDialog';
import { useProjectActions } from './useProjectActions';

/** A project's actions menu, opened by its `children`: rename its label, pin, hide, reorder, move or unregister it. */
export function ProjectActionsMenu(props: {
  project: ProjectRow;
  /** One action at a time, shared with the caller's other actions. */
  acting: boolean;
  act: ReturnType<typeof useAct>['act'];
  onChanged: () => void;
  onUnregistered: () => void;
  /** The button that opens it. */
  children: ReactNode;
}) {
  const menu = useProjectActions(props);
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>{props.children}</DropdownMenuTrigger>
        <DropdownMenuContent align="end">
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
