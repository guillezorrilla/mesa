import { MoreHorizontal, Plus, X } from 'lucide-react';
import { Fragment, type KeyboardEvent, type ReactNode, useRef } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Kbd } from '@/components/text/Kbd';
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from '@/components/ui/context-menu';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { WhenCommitted } from '@/features/git/blame/WhenCommitted';
import { moveAmong } from '@/lib/keyboard/moveAmong';
import { nameOf } from '@/lib/text/path';
import { cn } from '@/lib/utils';
import { useSelectedInView } from '@/lib/window/useSelectedInView';
import { type AnyTab, isFile, twinFolder } from '../tabs/tab';
import { fileIcon } from '../tree/fileIcon';
import type { TabAction } from './tabActions';

/** A tool's tab beside the files: its name and icon. */
export type ToolFace = { label: string; icon: ReactNode };

/**
 * The area's tabs, the one shown under the accent line. Arrows move between them, Delete closes
 * one; a right click, or the menu at the end, has what can be done to it.
 */
export function FileTabStrip(props: {
  tabs: readonly AnyTab[];
  active?: string;
  tools?: Readonly<Record<string, ToolFace>>;
  menuOf: (tab: AnyTab) => TabAction[][];
  onShow: (id: string) => void;
  onClose: (id: string) => void;
  onOpenFile?: () => void;
  /** Before the tabs. */
  start?: ReactNode;
  /** At the strip's end, after the menu. */
  end?: ReactNode;
  /** A menu opened or closed over the content, which a native view would hide. */
  onMenu?: (open: boolean) => void;
}) {
  const list = useRef<HTMLDivElement>(null);
  const active = props.tabs.find((tab) => tab.id === props.active);
  useSelectedInView(list, props.active);
  const onKeyDown = (event: KeyboardEvent<HTMLButtonElement>, tab: AnyTab) => {
    if (event.key === 'Delete' || event.key === 'Backspace') {
      event.preventDefault();
      props.onClose(tab.id);
      return;
    }
    const tabs = [...(list.current?.querySelectorAll('[role=tab]') ?? [])];
    // The tab shown goes with the focus.
    if (moveAmong(event, tabs, event.currentTarget, true))
      (document.activeElement as HTMLElement).click();
  };
  return (
    <div className="flex h-12 shrink-0 items-stretch border-b bg-card">
      {props.start && <div className="flex shrink-0 items-center border-r px-2">{props.start}</div>}
      <div
        ref={list}
        role="tablist"
        aria-label="Open files"
        className="flex min-w-0 flex-1 overflow-x-auto [scrollbar-width:none]"
      >
        {props.tabs.map((tab) => {
          const on = tab.id === props.active;
          const file = isFile(tab) ? tab : undefined;
          const [Icon, tone] = fileIcon(file?.path ?? '');
          const face = file
            ? {
                label: nameOf(file.path),
                icon: <Icon aria-hidden className={cn('size-4', tone)} />,
              }
            : props.tools?.[tab.id];
          if (!face) return null;
          const folder = file && twinFolder(file, props.tabs);
          return (
            <ContextMenu key={tab.id} onOpenChange={props.onMenu}>
              <ContextMenuTrigger asChild>
                <div
                  className={cn(
                    // One piece: the tab and its X draw no ground, focus ring or line of their own.
                    'group/tab relative flex shrink-0 items-center border-r has-[[role=tab]:focus-visible]:ring-[3px] has-[[role=tab]:focus-visible]:ring-ring/50 has-[[role=tab]:focus-visible]:ring-inset',
                    on
                      ? 'bg-background before:pointer-events-none before:absolute before:inset-x-0 before:top-0 before:h-0.5 before:bg-state-working'
                      : 'text-muted-foreground hover:bg-accent/50',
                  )}
                >
                  <button
                    type="button"
                    role="tab"
                    aria-selected={on}
                    aria-label={`${face.label}${folder ? ` in ${folder}` : ''}${file?.dirty ? ', not saved' : ''}`}
                    tabIndex={on || (!active && tab === props.tabs[0]) ? 0 : -1}
                    title={file?.path}
                    className="flex h-full max-w-60 items-center gap-2 pr-1 pl-3 text-sm outline-none hover:bg-transparent [&_svg]:shrink-0"
                    onClick={() => props.onShow(tab.id)}
                    onAuxClick={(event) => {
                      if (event.button === 1) props.onClose(tab.id);
                    }}
                    onKeyDown={(event) => onKeyDown(event, tab)}
                  >
                    {face.icon}
                    <span className="truncate">{face.label}</span>
                    {folder && (
                      <span className="max-w-24 truncate text-muted-foreground text-xs">
                        {folder}
                      </span>
                    )}
                  </button>
                  {file?.dirty && (
                    <span
                      data-testid="tab-unsaved"
                      aria-hidden
                      className="pointer-events-none absolute right-2.5 size-2 rounded-full bg-state-waiting group-focus-within/tab:hidden group-hover/tab:hidden"
                    />
                  )}
                  <IconButton
                    label={`Close ${face.label}`}
                    icon={X}
                    size="icon-xs"
                    tabIndex={-1}
                    className={cn(
                      'mr-1',
                      (!on || file?.dirty) &&
                        'opacity-0 focus-visible:opacity-100 group-focus-within/tab:opacity-100 group-hover/tab:opacity-100',
                    )}
                    onClick={() => props.onClose(tab.id)}
                  />
                </div>
              </ContextMenuTrigger>
              <ContextMenuContent className="w-60">
                <Actions
                  groups={props.menuOf(tab)}
                  item={ContextMenuItem}
                  rule={<ContextMenuSeparator />}
                />
              </ContextMenuContent>
            </ContextMenu>
          );
        })}
      </div>
      <div className="flex shrink-0 items-center gap-0.5 px-1.5">
        {props.onOpenFile && (
          <IconButton label="Open file" icon={Plus} onClick={props.onOpenFile} />
        )}
        {active && (
          <DropdownMenu onOpenChange={props.onMenu}>
            <DropdownMenuTrigger asChild>
              <IconButton label="Tab menu" icon={MoreHorizontal} />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-60">
              <Actions
                groups={props.menuOf(active)}
                item={DropdownMenuItem}
                rule={<DropdownMenuSeparator />}
              />
            </DropdownMenuContent>
          </DropdownMenu>
        )}
        {props.end}
      </div>
    </div>
  );
}

/** The same actions in either kind of menu. */
function Actions(props: {
  groups: TabAction[][];
  item: typeof ContextMenuItem | typeof DropdownMenuItem;
  rule: ReactNode;
}) {
  const Item = props.item;
  return props.groups.map((group, index) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: a menu's groups keep their place.
    <Fragment key={index}>
      {index > 0 && props.rule}
      {group.map(({ label, icon: Icon, shortcut, disabled, committed, run }) => {
        const item = (
          <Item key={label} disabled={disabled} onSelect={run}>
            {Icon ? <Icon aria-hidden className="size-4 shrink-0" /> : <span className="size-4" />}
            <span className="flex-1">{label}</span>
            {shortcut && <Kbd shortcut={shortcut} />}
          </Item>
        );
        return committed ? (
          <WhenCommitted key={label} {...committed}>
            {item}
          </WhenCommitted>
        ) : (
          item
        );
      })}
    </Fragment>
  ));
}
