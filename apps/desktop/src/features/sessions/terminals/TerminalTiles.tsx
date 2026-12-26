import type { Config, ProjectRow, TreeRow } from '@mesa/core';
import { DEFAULT_TERMINAL_PREFERENCES, reviewable } from '@mesa/core/browser';
import type { OpenWay } from '@/features/files/useOpenFile';
import type { WebLinkPlace } from '@/features/terminal/links/LinkMenuItems';
import { TerminalPanel } from './TerminalPanel';
import type { TerminalPanels } from './useTerminalPanels';

/**
 * The open terminal panels: only the selected session's shows when one is selected, unless Chat
 * `covered` it (it stays attached, hidden), and in the Grid the tiles of `gridProject` (or the
 * zoomed one).
 */
export function TerminalTiles({
  rows,
  panels,
  selectedSession,
  covered,
  gridMode,
  gridProject,
  terminalPreferences,
  projects,
  acting,
  onFileLink,
  onWebLink,
  onOpenTerminal,
}: {
  rows?: TreeRow[];
  panels: TerminalPanels;
  selectedSession?: string;
  covered?: boolean;
  gridMode?: boolean;
  gridProject: string;
  terminalPreferences?: Config['terminal'];
  projects?: readonly ProjectRow[];
  acting: boolean;
  onFileLink?: (session: string, target: string, way: OpenWay) => void;
  onWebLink: (session: string, url: string, place?: WebLinkPlace) => void;
  onOpenTerminal: (id: string) => void;
}) {
  const { liveRows, zoomed } = panels;
  const messageActions =
    terminalPreferences?.messageActions ?? DEFAULT_TERMINAL_PREFERENCES.messageActions;
  // A session's terminal takes its project's theme, which is the profile's unless mesa.yaml overrides it.
  const preferences = (id: string) => {
    const project = rows?.find((row) => row.id === id)?.project;
    const theme = projects?.find((row) => row.name === project)?.terminalTheme;
    return terminalPreferences && theme ? { ...terminalPreferences, theme } : terminalPreferences;
  };
  /** A panel's window, so a swap, which moves its session to a new one, remounts it. */
  const panelWindow = (id: string) => {
    const row = rows?.find((r) => r.id === id);
    return row?.managed ? row.tmux.window : '';
  };
  return panels.panels.map((id) => (
    <div
      // A swap moves the session to a new window: its terminal attaches there afresh.
      key={`${id}-${panelWindow(id)}`}
      data-testid={gridMode ? 'grid-tile' : undefined}
      hidden={
        selectedSession
          ? id !== selectedSession || covered
          : gridMode
            ? (gridProject !== 'all' &&
                !liveRows.some((row) => row.id === id && row.project === gridProject)) ||
              (Boolean(zoomed) && zoomed !== id)
            : true
      }
      className={
        selectedSession
          ? 'h-full min-w-0 flex-1'
          : gridMode
            ? zoomed === id
              ? 'col-span-full h-[70vh] min-w-[320px]'
              : 'h-[380px] min-w-[320px] resize overflow-auto'
            : undefined
      }
    >
      <TerminalPanel
        sessionId={id}
        agent={rows?.find((row) => row.id === id)?.agent}
        preferences={preferences(id)}
        onFileLink={onFileLink}
        onWebLink={onWebLink}
        busy={acting}
        onOpenExternal={() => onOpenTerminal(id)}
        onClose={() => panels.close(id)}
        grid={gridMode}
        selected={Boolean(selectedSession)}
        focus={id === selectedSession && !covered}
        held={rows?.some((row) => row.id === id && row.managed && row.held)}
        zoomed={zoomed === id}
        onZoom={() => panels.toggleZoom(id)}
        messageActions={messageActions && rows?.some((row) => row.id === id && reviewable(row))}
      />
    </div>
  ));
}
