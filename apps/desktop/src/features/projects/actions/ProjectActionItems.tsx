import type { ComponentType, ReactNode } from 'react';
import type { ProjectAction, useProjectActions } from './useProjectActions';

/** A project's actions as the items of a menu, drawn with that menu's own `Item` and `Separator`. */
export function ProjectActionItems({
  menu,
  Item,
  Separator,
}: {
  menu: ReturnType<typeof useProjectActions>;
  Item: ComponentType<{
    variant: 'default' | 'destructive';
    disabled: boolean | undefined;
    onSelect: () => void;
    children: ReactNode;
  }>;
  Separator: ComponentType;
}) {
  const item = (action: ProjectAction) => (
    <Item
      key={action.label}
      variant={action.destructive ? 'destructive' : 'default'}
      disabled={action.disabled}
      onSelect={action.onSelect}
    >
      {action.icon && <action.icon aria-hidden className="size-4" />}
      {action.label}
    </Item>
  );
  return (
    <>
      {menu.places.map(item)}
      {menu.places.length > 0 && <Separator />}
      {menu.actions.map(item)}
    </>
  );
}
