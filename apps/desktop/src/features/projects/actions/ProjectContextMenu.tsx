import type { ProjectRow } from '@mesa/core';
import type { ReactNode } from 'react';
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from '@/components/ui/context-menu';
import { useAct } from '@/lib/calls/useAct';
import { ProjectActionDialog } from './ProjectActionDialog';
import { ProjectActionItems } from './ProjectActionItems';
import { useProjectActions } from './useProjectActions';

/** A sidebar project's right-click menu, with the project screen's actions. */
export function ProjectContextMenu(props: {
  project: ProjectRow;
  onChanged: () => void;
  onUnregistered: () => void;
  /** Starts a plain terminal session in it, where the menu offers that. */
  onTerminal?: () => void;
  /** The project's row. */
  children: ReactNode;
}) {
  const { acting, act } = useAct();
  const menu = useProjectActions({ ...props, acting, act });
  return (
    <>
      <ContextMenu>
        <ContextMenuTrigger asChild>{props.children}</ContextMenuTrigger>
        <ContextMenuContent>
          <ProjectActionItems menu={menu} Item={ContextMenuItem} Separator={ContextMenuSeparator} />
        </ContextMenuContent>
      </ContextMenu>
      <ProjectActionDialog project={props.project} actions={menu} />
    </>
  );
}
