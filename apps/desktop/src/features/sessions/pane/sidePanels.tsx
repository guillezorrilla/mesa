import type { TreeRow } from '@mesa/core';
import { diffable, FIXED_SHORTCUTS, GENERAL_PROJECT, sessionFolder } from '@mesa/core/browser';
import {
  Bot as BotIcon,
  Folder,
  GitBranch,
  GitCompareArrows,
  Globe,
  Link2,
  ListChecks,
  ScrollText,
  Search,
  Users,
} from 'lucide-react';
import { useRef } from 'react';
import { BotAvatar } from '@/features/bots/avatar/BotAvatar';
import { botLabel } from '@/features/bots/botName';
import { BotPanel } from '@/features/bots/panel/BotPanel';
import { LogsPanel } from '@/features/logs/local/LogsPanel';
import type { LogsActions } from '@/features/logs/local/useSessionLogs';
import { CrewPanel } from '../crew/CrewPanel';
import { crewStamp } from '../crew/crewPlan';
import { DiffPanel } from '../diff/DiffPanel';
import { BrowserPanel } from '../review/browser/BrowserPanel';
import { SharedPanel } from '../share/SharedPanel';
import { ChecksColumn } from './checks/ChecksColumn';
import { FilesColumn } from './files/FilesColumn';
import { SearchColumn } from './files/SearchColumn';
import { GitPanel } from './git/GitPanel';
import type { SidePanel, SidePanelId } from './panelTypes';

export const projectOf = (row: TreeRow) =>
  row.managed && row.project !== GENERAL_PROJECT ? row.project : undefined;
/** The folder a session works in, none for its project's own. */
export const checkoutOf = (row: TreeRow) => (row.managed ? sessionFolder(row) : undefined);
export const branchOf = (row: TreeRow) =>
  row.managed ? (row.cwd ? row.gitBranch || undefined : row.worktree?.branch) : undefined;

/** The Logs stream is the selected session's only: another's panel waits on the last it had. */
function KeptLogs({ logs }: { logs?: LogsActions }) {
  const last = useRef(logs);
  if (logs) last.current = logs;
  return last.current && <LogsPanel logs={last.current} />;
}

/**
 * Every panel the side pane can show beside a session, in the order of the column's icons
 * (CONTEXT.md, Side pane). A new panel is one entry here: the pane, its switch, its menu, its keys and the shortcuts
 * list read this.
 */
const PANELS = [
  {
    id: 'bot',
    label: 'Bot',
    place: 'column',
    icon: BotIcon,
    shortcut: 'Mod+Shift+O',
    face: ({ bot }) =>
      bot && { label: botLabel(bot.name), picture: <BotAvatar avatar={bot.avatar} size={16} /> },
    available: ({ bot }) => Boolean(bot),
    render: ({ row, target, suggest, openRun, shownRun }) =>
      row.managed && (
        <BotPanel
          row={row}
          asked={target.botTarget}
          suggest={row.home ? suggest : undefined}
          onRun={openRun}
          shownRun={shownRun}
        />
      ),
  },
  {
    id: 'shared',
    label: 'Shared',
    place: 'column',
    icon: Link2,
    shortcut: 'Mod+Shift+S',
    available: ({ row }) => row.managed && Boolean(row.shareFiles),
    render: ({ row, show }) => (
      <SharedPanel
        sessionId={row.id}
        onOpenDiff={diffable(row) && projectOf(row) ? () => show('diff') : undefined}
      />
    ),
  },
  {
    id: 'files',
    label: 'Files',
    place: 'column',
    icon: Folder,
    shortcut: 'Mod+Shift+E',
    available: ({ row }) => Boolean(projectOf(row)),
    render: ({ row, file, search }) => {
      const project = projectOf(row);
      return (
        project && (
          <FilesColumn
            session={row.id}
            project={project}
            checkout={checkoutOf(row)}
            file={file}
            onSearch={search}
          />
        )
      );
    },
  },
  {
    id: 'search',
    label: 'Search',
    place: 'column',
    icon: Search,
    shortcut: FIXED_SHORTCUTS.findInFiles,
    available: ({ row }) => Boolean(projectOf(row)),
    render: ({ row, target }) => {
      const project = projectOf(row);
      return (
        project && (
          <SearchColumn
            session={row.id}
            project={project}
            checkout={checkoutOf(row)}
            asked={target.searchTarget}
          />
        )
      );
    },
  },
  {
    id: 'git',
    label: 'Git',
    place: 'column',
    icon: GitBranch,
    shortcut: 'Mod+Shift+G',
    available: ({ row }) => Boolean(projectOf(row)),
    render: ({ row, pr, file, show }) => {
      const project = projectOf(row);
      return (
        project && (
          <GitPanel
            session={row.id}
            project={project}
            checkout={checkoutOf(row)}
            pr={pr?.number}
            shown={file?.path}
            all={
              diffable(row)
                ? { shortcut: panelOf('diff').shortcut, show: () => show('diff') }
                : undefined
            }
            onChecks={() => show('checks')}
          />
        )
      );
    },
  },
  {
    id: 'diff',
    label: 'Diff',
    place: 'area',
    tab: 'All changes',
    icon: GitCompareArrows,
    shortcut: 'Mod+Shift+D',
    available: ({ row }) => diffable(row) && Boolean(projectOf(row)),
    render: ({ row, full }) => {
      const project = projectOf(row);
      return (
        diffable(row) &&
        project && (
          <DiffPanel
            sessionId={row.id}
            project={project}
            checkout={checkoutOf(row)}
            branch={branchOf(row)}
            state={row.lastState.state}
            full={full}
          />
        )
      );
    },
  },
  {
    id: 'checks',
    label: 'Checks',
    place: 'column',
    icon: ListChecks,
    shortcut: 'Mod+Shift+H',
    available: ({ row, branch }) => Boolean(projectOf(row) && branch),
    alert: ({ pr }) => (pr?.failing ? 'a check fails' : undefined),
    render: ({ row, branch }) => {
      const project = projectOf(row);
      return (
        project &&
        branch && (
          <ChecksColumn
            session={row.id}
            project={project}
            checkout={checkoutOf(row)}
            branch={branch}
          />
        )
      );
    },
  },
  {
    id: 'crew',
    label: 'Crew',
    place: 'column',
    icon: Users,
    shortcut: 'Mod+Shift+C',
    available: ({ row, coordinates }) => row.managed && (row.children.length > 0 || coordinates),
    render: ({ row, rows, crew }) => (
      <CrewPanel
        sessionId={row.id}
        project={projectOf(row)}
        // Its children's states, so the Crew reads again when one changes.
        stamp={crewStamp(row.managed ? row : undefined, rows)}
        actions={crew}
      />
    ),
  },
  {
    id: 'browser',
    label: 'Browser',
    place: 'area',
    icon: Globe,
    shortcut: 'Mod+Shift+B',
    available: ({ row }) => row.managed,
    render: ({ row, target, covered }) => (
      <BrowserPanel sessionId={row.id} target={target.browserTarget} covered={covered} />
    ),
    closed: (session, platform) => void platform.browser.close(session).catch(() => undefined),
  },
  {
    id: 'logs',
    label: 'Logs',
    place: 'column',
    icon: ScrollText,
    shortcut: 'Mod+Shift+L',
    available: ({ logs }) => Boolean(logs),
    alert: ({ logs }) => (logs?.watch.dot ? 'a new error' : undefined),
    render: ({ logs }) => <KeptLogs logs={logs} />,
  },
] as const satisfies readonly SidePanel[];

export const SIDE_PANELS: readonly SidePanel[] = PANELS;
export const panelOf = (id: SidePanelId) =>
  SIDE_PANELS.find((panel) => panel.id === id) as SidePanel;
