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
import { ProjectActionDialog } from './ProjectActionDialog';
import { ProjectActionItems } from './ProjectActionItems';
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
          <ProjectActionItems
            menu={menu}
            Item={DropdownMenuItem}
            Separator={DropdownMenuSeparator}
          />
        </DropdownMenuContent>
      </DropdownMenu>
      <ProjectActionDialog project={props.project} actions={menu} />
    </>
  );
}
