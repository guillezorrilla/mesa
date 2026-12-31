import type { ApiRequest } from '@mesa/core/browser';
import { X } from 'lucide-react';
import { Fragment } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Kbd } from '@/components/text/Kbd';
import { Button } from '@/components/ui/button';
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from '@/components/ui/context-menu';
import { methodColor } from './editor/methodColor';
import type { TabAction } from './useStudioTabs';

export function RequestTab({
  request,
  dirty,
  menu,
  active,
  focusable,
  open,
  close,
}: {
  request: ApiRequest;
  dirty: boolean;
  menu: TabAction[][];
  active: boolean;
  focusable: boolean;
  open: () => void;
  close: () => void;
}) {
  const name = request.name || 'Untitled request';
  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>
        <div
          aria-current={active}
          className="group/tab flex min-w-24 max-w-52 items-center rounded-md text-muted-foreground hover:bg-accent/50 aria-current:bg-picked aria-current:text-foreground"
        >
          <Button
            variant="ghost"
            role="tab"
            aria-selected={active}
            tabIndex={focusable ? 0 : -1}
            className="min-w-0 flex-1 scroll-mr-6 justify-start gap-1 px-2 pr-0 hover:bg-transparent focus-visible:ring-inset"
            title={dirty ? `${name} (unsaved changes)` : name}
            aria-description={dirty ? 'Unsaved changes' : undefined}
            size="sm"
            onClick={open}
          >
            <span
              className={`max-w-[65%] shrink-0 truncate font-mono text-[11px] font-semibold ${methodColor(request.method)}`}
            >
              {request.client?.kind ?? request.method}
            </span>
            <span className="truncate font-normal text-[13px]">{name}</span>
          </Button>
          <IconButton
            icon={X}
            tabIndex={active ? 0 : -1}
            size="icon-xs"
            label={`Close ${name}`}
            aria-description={dirty ? 'Unsaved changes' : undefined}
            className={
              dirty
                ? 'relative after:absolute after:size-2 after:rounded-full after:bg-state-waiting hover:after:hidden focus-visible:after:hidden [&:not(:hover,:focus-visible)>svg]:invisible'
                : 'opacity-0 group-hover/tab:opacity-100 group-focus-within/tab:opacity-100 group-aria-current/tab:opacity-100 focus-visible:ring-inset'
            }
            onClick={close}
          />
        </div>
      </ContextMenuTrigger>
      <ContextMenuContent className="w-56">
        {menu.map((group, index) => (
          <Fragment key={group[0]?.label}>
            {index > 0 && <ContextMenuSeparator />}
            {group.map(({ label, shortcut, disabled, run }) => (
              <ContextMenuItem key={label} disabled={disabled} onSelect={run}>
                <span className="flex-1">{label}</span>
                {shortcut && <Kbd shortcut={shortcut} />}
              </ContextMenuItem>
            ))}
          </Fragment>
        ))}
      </ContextMenuContent>
    </ContextMenu>
  );
}
