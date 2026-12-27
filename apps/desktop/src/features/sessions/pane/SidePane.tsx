import type { TreeRow } from '@mesa/core';
import { ArrowLeft, X } from 'lucide-react';
import { Activity, type KeyboardEvent, type MouseEvent, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ResizeHandle } from '@/components/layout/ResizeHandle';
import { Button } from '@/components/ui/button';
import { TooltipProvider } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';
import { SessionQuickOpen } from './files/SessionQuickOpen';
import { PaneMenu } from './header/PaneMenu';
import { PaneSwitch } from './header/PaneSwitch';
import { PaneTip } from './header/PaneTip';
import { focusPane } from './paneFocus';
import type { PanelContext } from './panelTypes';
import { SessionArea } from './SessionArea';
import { branchOf, SIDE_PANELS } from './sidePanels';
import { useClosedPanels } from './useClosedPanels';
import { AREA_WIDTH, SESSION_MIN } from './usePaneLayout';
import type { SidePaneView } from './useSidePane';
import type { useSidePanel } from './useSidePanel';

/**
 * What stands beside a session: its file area, then the column, whose icons show a panel beside
 * them or open one as a tab of the area. Only the selected session's open ones show; the others it
 * opened, and other sessions', stay mounted but hidden (Activity), so each is as it was when you
 * go back: the open file, the scroll, the page, a half-written note.
 */
export function SidePane(props: {
  toolsHost?: PanelContext['toolsHost'];
  onChat?: () => void;
  view: SidePaneView;
  side: ReturnType<typeof useSidePanel>;
  rows?: readonly TreeRow[];
  selectedSession?: string;
  crew: PanelContext['crew'];
  logs?: PanelContext['logs'];
  suggest?: PanelContext['suggest'];
  openRun?: PanelContext['openRun'];
  shownRun?: PanelContext['shownRun'];
  /** The session shows no terminal or chat: the pane fills the area under its bar. */
  fill?: boolean;
}) {
  const { view, side, rows, selectedSession } = props;
  const { layout, covers, open, area, pane } = view;
  const [menu, setMenu] = useState<boolean | { x: number; y: number }>(false);
  const openMenu = (event: MouseEvent) => {
    if (event.defaultPrevented) return;
    event.preventDefault();
    setMenu({ x: event.clientX, y: event.clientY });
  };
  const beside = !covers && !props.fill;
  const rowOf = (id?: string) => rows?.find((each) => each.id === id);
  const selected = rowOf(selectedSession);
  const mounted = Object.entries(side.panes).flatMap(([id, held]) => {
    const row = rowOf(id);
    if (!row || !held) return [];
    return SIDE_PANELS.filter((panel) => held.kept.includes(panel.id)).map((panel) => ({
      session: id,
      panel,
      row,
      shown: id === selectedSession && held.open && panel.id === held.panel,
    }));
  });
  useClosedPanels(mounted);
  const contextOf = (row: TreeRow): PanelContext => {
    const own = row.id === selectedSession;
    return {
      row,
      rows,
      covered: Boolean(menu),
      target: side.targets[row.id] ?? {},
      crew: props.crew,
      show: view.pick,
      search: view.search,
      toolsHost: own ? props.toolsHost : undefined,
      onChat: props.onChat,
      file: own ? side.file : undefined,
      logs: own ? props.logs : undefined,
      branch: own ? view.branch : branchOf(row),
      pr: own ? view.pr : undefined,
      suggest: own ? props.suggest : undefined,
      openRun: props.openRun,
      shownRun: own ? props.shownRun : undefined,
      full: layout.full,
    };
  };
  // Escape anywhere in the pane goes back to the session, unless something in it used the key.
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (event.key !== 'Escape' || event.defaultPrevented || event.nativeEvent.isComposing) return;
    // An open menu's or dialog's Escape bubbles here through React's tree.
    if (!event.currentTarget.contains(event.target as Node)) return;
    // The editor has its own uses for it: a selection, a suggestion, Vim's normal mode.
    if ((event.target as Element).closest('.monaco-editor')) return;
    event.preventDefault();
    view.toSession();
  };
  const back = covers && (
    <Button variant="outline" size="sm" className="mr-1" onClick={view.toSession}>
      <ArrowLeft aria-hidden /> Session
    </Button>
  );
  const icons = (
    <PaneSwitch
      vertical={layout.vertical}
      onContextMenu={openMenu}
      panels={view.listed}
      current={open}
      alerts={view.alerts}
      onPick={view.pick}
    />
  );
  const edge = layout.left ? 'right' : 'left';
  const border = layout.left ? 'border-r' : 'border-l';
  return (
    <TooltipProvider disableHoverableContent>
      <aside
        ref={pane}
        aria-label="Side pane"
        data-full={covers || undefined}
        onKeyDown={onKeyDown}
        className={cn(
          'flex min-h-0 bg-panel',
          layout.left && 'flex-row-reverse',
          covers
            ? 'absolute inset-0 z-20'
            : props.fill
              ? 'min-w-0 flex-1'
              : 'relative h-full shrink-0',
        )}
        style={
          !open && !area
            ? { display: 'none' }
            : beside
              ? { maxWidth: `calc(100% - ${SESSION_MIN}px)` }
              : undefined
        }
      >
        {view.quickOpen.open && selected && (
          <SessionQuickOpen row={selected} onClose={view.quickOpen.close} />
        )}
        <div
          data-part="area"
          // It gives way before the column does, each down to its slimmest.
          className={cn('relative flex flex-col', beside ? cn('shrink-[999]', border) : 'flex-1')}
          style={
            !area
              ? { display: 'none' }
              : {
                  width: beside ? layout.areaWidth : undefined,
                  minWidth: open ? AREA_WIDTH.min : 0,
                }
          }
        >
          {beside && area && (
            <ResizeHandle
              label="Resize file area"
              edge={edge}
              width={layout.areaWidth}
              bounds={AREA_WIDTH}
              keep={SESSION_MIN + (open ? layout.width : 0)}
              onWidth={layout.resizeArea}
            />
          )}
          {Object.entries(side.areas).map(([id, tabs]) => {
            const row = rowOf(id);
            return (
              row && (
                <SessionArea
                  key={id}
                  row={row}
                  tabs={tabs}
                  view={view}
                  shown={area && id === selectedSession}
                  context={contextOf(row)}
                  start={back}
                />
              )
            );
          })}
        </div>
        <div
          data-part="column"
          className={cn(
            'relative flex min-h-0',
            layout.left && 'flex-row-reverse',
            beside || area ? border : 'min-w-0 flex-1',
          )}
          style={
            !open
              ? { display: 'none' }
              : beside || area
                ? { width: layout.width, minWidth: area ? layout.bounds.min : 0 }
                : undefined
          }
        >
          {(beside || area) && open && (
            <ResizeHandle
              label="Resize side pane"
              edge={edge}
              width={layout.width}
              bounds={layout.bounds}
              keep={(beside ? SESSION_MIN : 0) + (area ? AREA_WIDTH.min : 0)}
              onWidth={layout.resize}
            />
          )}
          <div
            className={cn(
              'group/pane @container flex min-w-0 flex-1 flex-col',
              layout.vertical && (layout.left ? 'border-l' : 'border-r'),
            )}
          >
            <div
              role="toolbar"
              aria-label="Side pane controls"
              onContextMenu={openMenu}
              className="flex h-11 shrink-0 items-center gap-1 border-b px-1.5 group-focus-within/pane:border-ring group-focus-within/pane:shadow-[inset_0_-1px_0_var(--ring)]"
            >
              {!area && back}
              {layout.vertical ? (
                <h2 className="mr-auto truncate px-2 font-medium text-sm">
                  {view.listed.find((panel) => panel.id === open)?.label}
                </h2>
              ) : (
                icons
              )}
              <PaneMenu
                panels={view.listed}
                current={open}
                layout={layout}
                onPick={view.pick}
                onSession={view.toSession}
                onReturnFocus={() => focusPane(pane.current, layout.slim ? undefined : 'column')}
                at={typeof menu === 'object' ? menu : undefined}
                onOpenChange={setMenu}
              />
              <PaneTip
                text={area ? 'Close the side panels, the file area stays' : 'Close the side panels'}
                end
              >
                <IconButton
                  label="Close side panels"
                  icon={X}
                  title={undefined}
                  onClick={view.close}
                />
              </PaneTip>
            </div>
            {mounted.map(({ session, panel, row, shown }) => (
              <Activity key={`${session}-${panel.id}`} mode={shown ? 'visible' : 'hidden'}>
                {panel.render(contextOf(row))}
              </Activity>
            ))}
          </div>
          {layout.vertical && icons}
        </div>
      </aside>
    </TooltipProvider>
  );
}
