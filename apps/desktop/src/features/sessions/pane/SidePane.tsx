import type { TreeRow } from '@mesa/core';
import { ArrowLeft, X } from 'lucide-react';
import { Activity, type KeyboardEvent, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { ResizeHandle } from '@/components/layout/ResizeHandle';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { PaneMenu } from './PaneMenu';
import { PaneSwitch } from './PaneSwitch';
import { type PanelContext, SIDE_PANELS } from './sidePanels';
import { useClosedPanels } from './useClosedPanels';
import { PANE_WIDTH, SESSION_MIN } from './usePaneLayout';
import type { SidePaneView } from './useSidePane';
import type { Panes } from './useSidePanel';

/**
 * The one pane beside a session and the frame of every side panel: its edge, the header with the
 * switch, the menu and Close, and the panels under it. Only the selected session's open panel
 * shows; the others it opened, and other sessions', stay mounted but hidden (Activity), so each is
 * as it was when you go back: the open file, the scroll, the page, a half-written note.
 */
export function SidePane(props: {
  view: SidePaneView;
  rows?: readonly TreeRow[];
  panes: Panes;
  selectedSession?: string;
  crew: PanelContext['crew'];
  logs?: PanelContext['logs'];
  suggest?: PanelContext['suggest'];
  openRun?: PanelContext['openRun'];
  shownRun?: PanelContext['shownRun'];
  /** The session shows no terminal or chat: the pane fills the area under its bar. */
  fill?: boolean;
}) {
  const { view } = props;
  const { layout, covers } = view;
  const [menuOpen, setMenuOpen] = useState(false);
  const beside = !covers && !props.fill;
  const mounted = Object.entries(props.panes).flatMap(([id, pane]) => {
    const row = props.rows?.find((each) => each.id === id);
    if (!row || !pane) return [];
    return SIDE_PANELS.filter((panel) => pane.kept.includes(panel.id)).map((panel) => ({
      session: id,
      panel,
      row,
      target: pane.target,
      shown: id === props.selectedSession && pane.open && panel.id === pane.panel,
    }));
  });
  useClosedPanels(mounted);
  // Escape anywhere in the pane goes back to the session, unless something in it used the key.
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (event.key !== 'Escape' || event.defaultPrevented || event.nativeEvent.isComposing) return;
    // An open menu's or dialog's Escape bubbles here through React's tree.
    if (!event.currentTarget.contains(event.target as Node)) return;
    event.preventDefault();
    view.toSession();
  };
  return (
    <aside
      ref={view.pane}
      aria-label="Side pane"
      data-full={covers || undefined}
      onKeyDown={onKeyDown}
      className={cn(
        'group/pane flex min-h-0 flex-col bg-sidebar',
        covers
          ? 'absolute inset-0 z-20'
          : props.fill
            ? 'min-w-0 flex-1'
            : cn('relative h-full shrink-0', layout.left ? 'border-r' : 'border-l'),
      )}
      style={
        !view.open
          ? { display: 'none' }
          : beside
            ? { width: layout.width, maxWidth: `calc(100% - ${SESSION_MIN}px)` }
            : undefined
      }
    >
      {beside && (
        <ResizeHandle
          label="Resize side pane"
          edge={layout.left ? 'right' : 'left'}
          width={layout.width}
          bounds={PANE_WIDTH}
          keep={SESSION_MIN}
          onWidth={layout.resize}
        />
      )}
      <header className="flex min-h-12 shrink-0 items-center gap-1 border-b px-2 group-focus-within/pane:border-ring group-focus-within/pane:shadow-[inset_0_-1px_0_var(--ring)]">
        {covers && (
          <Button variant="outline" size="sm" className="mr-1" onClick={view.toSession}>
            <ArrowLeft aria-hidden /> Session
          </Button>
        )}
        <PaneSwitch panels={view.listed} open={view.open} alerts={view.alerts} onPick={view.pick} />
        <span className="ml-auto" />
        <PaneMenu
          panels={view.listed}
          open={view.open}
          layout={layout}
          onPick={view.pick}
          onSession={view.toSession}
          onOpenChange={setMenuOpen}
        />
        <IconButton label="Close side pane" icon={X} onClick={view.close} />
      </header>
      {mounted.map(({ session, panel, row, target, shown }) => (
        <Activity key={`${session}-${panel.id}`} mode={shown ? 'visible' : 'hidden'}>
          {panel.render({
            row,
            rows: props.rows,
            target,
            crew: props.crew,
            show: view.pick,
            logs: session === props.selectedSession ? props.logs : undefined,
            suggest: session === props.selectedSession ? props.suggest : undefined,
            openRun: props.openRun,
            shownRun: session === props.selectedSession ? props.shownRun : undefined,
            full: layout.full,
            covered: menuOpen,
          })}
        </Activity>
      ))}
    </aside>
  );
}
