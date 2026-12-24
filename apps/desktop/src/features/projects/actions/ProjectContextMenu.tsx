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
          {menu.places.map((place) => (
            <ContextMenuItem key={place.label} disabled={place.disabled} onSelect={place.onSelect}>
              {place.icon && <place.icon aria-hidden />}
              {place.label}
            </ContextMenuItem>
          ))}
          {menu.places.length > 0 && <ContextMenuSeparator />}
          {menu.actions.map((action) => (
            <ContextMenuItem
              key={action.label}
              variant={action.destructive ? 'destructive' : 'default'}
              disabled={action.disabled}
              onSelect={action.onSelect}
            >
              {action.icon && <action.icon aria-hidden />}
              {action.label}
            </ContextMenuItem>
          ))}
        </ContextMenuContent>
      </ContextMenu>
      <ProjectActionDialog project={props.project} actions={menu} />
    </>
  );
}
