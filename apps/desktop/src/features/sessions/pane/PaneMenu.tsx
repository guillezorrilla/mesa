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
import { Kbd } from '@/components/text/Kbd';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import type { ListedPanel, SidePanelId } from './sidePanels';
import type { PaneLayout } from './usePaneLayout';

/**
 * The pane's menu: its panels with their keys, Back to the session, and where the pane sits, which
 * a narrow window leaves no choice in.
 */
export function PaneMenu(props: {
  panels: readonly ListedPanel[];
  open: readonly SidePanelId[];
  layout: PaneLayout;
  onPick: (panel: SidePanelId) => void;
  onSession: () => void;
  onOpenChange: (open: boolean) => void;
}) {
  const { layout } = props;
  // Back goes once the menu has let the keyboard go, which would otherwise return to its button.
  const back = useRef(false);
  return (
    <DropdownMenu onOpenChange={props.onOpenChange}>
      <DropdownMenuTrigger asChild>
        <IconButton label="Side pane menu" icon={MoreHorizontal} />
      </DropdownMenuTrigger>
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
        {props.panels.map((panel) => (
          <Item
            key={panel.id}
            icon={panel.icon}
            picture={panel.picture}
            label={panel.label}
            shortcut={panel.shortcut}
            current={props.open.includes(panel.id)}
            onSelect={() => props.onPick(panel.id)}
          />
        ))}
        <DropdownMenuSeparator />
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
      </DropdownMenuContent>
    </DropdownMenu>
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
      className={props.current ? 'bg-accent' : undefined}
      onSelect={props.onSelect}
    >
      {props.picture ?? <props.icon aria-hidden className="size-4 shrink-0" />}
      <span className="flex-1">{props.label}</span>
      {props.shortcut && <Kbd shortcut={props.shortcut} />}
    </DropdownMenuItem>
  );
}
