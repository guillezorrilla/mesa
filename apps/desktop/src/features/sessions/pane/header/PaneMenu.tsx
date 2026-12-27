import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import {
  CornerUpLeft,
  type LucideIcon,
  Maximize2,
  Minimize2,
  MoreHorizontal,
  PanelLeft,
  PanelRight,
} from 'lucide-react';
import { type ReactNode, useRef } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { PointMenu } from '@/components/controls/PointMenu';
import { Kbd } from '@/components/text/Kbd';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import type { ListedPanel, SidePanelId } from '../panelTypes';
import type { PaneLayout } from '../usePaneLayout';
import { PaneTip } from './PaneTip';

/**
 * The pane's menu: its panels with their keys, what opens as a tab apart, Back to the session, and where the pane sits, which
 * a narrow window leaves no choice in.
 */
export function PaneMenu(props: {
  panels: readonly ListedPanel[];
  /** The panel the column shows. */
  current?: SidePanelId;
  layout: PaneLayout;
  onPick: (panel: SidePanelId) => void;
  onSession: () => void;
  at?: { x: number; y: number };
  onOpenChange: (open: boolean) => void;
}) {
  const { layout } = props;
  // Back goes once the menu has let the keyboard go, which would otherwise return to its button.
  const back = useRef(false);
  const items = (place: ListedPanel['place']) =>
    props.panels
      .filter((panel) => panel.place === place)
      .map((panel) => (
        <Item
          key={panel.id}
          icon={panel.icon}
          picture={panel.picture}
          label={panel.label}
          shortcut={panel.shortcut}
          current={panel.id === props.current}
          onSelect={() => props.onPick(panel.id)}
        />
      ));
  const openers = items('area');
  const choices = (
    <>
      {items('column')}
      <DropdownMenuSeparator />
      {openers}
      {openers.length > 0 && <DropdownMenuSeparator />}
      <Item
        icon={CornerUpLeft}
        label="Back to the session"
        shortcut={FIXED_SHORTCUTS.focusPane}
        onSelect={() => {
          back.current = true;
        }}
      />
      {!layout.narrow && (
        <>
          <Item
            icon={layout.left ? PanelRight : PanelLeft}
            label={layout.left ? 'Move to the right' : 'Move to the left'}
            onSelect={() => layout.setLeft(!layout.left)}
          />
          <Item
            icon={layout.full ? Minimize2 : Maximize2}
            label={layout.full ? 'Beside the session' : 'Full width'}
            shortcut={FIXED_SHORTCUTS.fullPane}
            onSelect={() => layout.setFull(!layout.full)}
          />
        </>
      )}
      <DropdownMenuSeparator />
      <DropdownMenuLabel>Sidebar orientation</DropdownMenuLabel>
      <DropdownMenuCheckboxItem checked={layout.vertical} onSelect={() => layout.setVertical(true)}>
        Vertical
      </DropdownMenuCheckboxItem>
      <DropdownMenuCheckboxItem
        checked={!layout.vertical}
        onSelect={() => layout.setVertical(false)}
      >
        Horizontal
      </DropdownMenuCheckboxItem>
    </>
  );
  return (
    <>
      {props.at && (
        <PointMenu
          at={props.at}
          onClose={() => props.onOpenChange(false)}
          onClosed={() => {
            if (back.current) {
              back.current = false;
              props.onSession();
            }
          }}
        >
          {choices}
        </PointMenu>
      )}
      <DropdownMenu onOpenChange={props.onOpenChange}>
        <PaneTip text="Side pane menu" end>
          <DropdownMenuTrigger asChild>
            <IconButton label="Side pane menu" icon={MoreHorizontal} title={undefined} />
          </DropdownMenuTrigger>
        </PaneTip>
        <DropdownMenuContent
          align="end"
          className="w-60"
          onCloseAutoFocus={(event) => {
            if (!back.current) return;
            back.current = false;
            event.preventDefault();
            props.onSession();
          }}
        >
          {choices}
        </DropdownMenuContent>
      </DropdownMenu>
    </>
  );
}

function Item(props: {
  icon: LucideIcon;
  picture?: ReactNode;
  label: string;
  shortcut?: string;
  current?: boolean;
  onSelect: () => void;
}) {
  return (
    <DropdownMenuItem
      aria-current={props.current || undefined}
      className={props.current ? 'bg-picked' : undefined}
      onSelect={props.onSelect}
    >
      {props.picture ?? <props.icon aria-hidden className="size-4 shrink-0" />}
      <span className="flex-1">{props.label}</span>
      {props.shortcut && <Kbd shortcut={props.shortcut} />}
    </DropdownMenuItem>
  );
}
