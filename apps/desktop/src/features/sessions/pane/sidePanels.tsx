import type { Bot, TreeRow } from '@mesa/core';
import { diffable, FIXED_SHORTCUTS, GENERAL_PROJECT, sessionFolder } from '@mesa/core/browser';
import {
  Bot as BotIcon,
  Folder,
  GitBranch,
  GitCompareArrows,
  Globe,
  Link2,
  ListChecks,
  type LucideIcon,
  ScrollText,
  Search,
  Users,
} from 'lucide-react';
import { type ReactNode, useRef } from 'react';
import { BotAvatar } from '@/features/bots/avatar/BotAvatar';
import { botLabel } from '@/features/bots/botName';
import { BotPanel } from '@/features/bots/panel/BotPanel';
import type { OpenRun } from '@/features/bots/panel/ChatsTab';
import type { FileAsked } from '@/features/files/search/useFileSearch';
import type { FileTab } from '@/features/files/tabs/tab';
import { LogsPanel } from '@/features/logs/local/LogsPanel';
import type { LogsActions } from '@/features/logs/local/useSessionLogs';
import type { BranchPr } from '@/features/prs/checks/useBranchPr';
import type { Platform } from '@/lib/bridge/platform';
import { type CrewActions, CrewPanel } from '../crew/CrewPanel';
import { crewStamp } from '../crew/crewPlan';
import { DiffPanel } from '../diff/DiffPanel';
import { BrowserPanel, type BrowserTarget } from '../review/browser/BrowserPanel';
import { SharedPanel } from '../share/SharedPanel';
import { ChecksColumn } from './checks/ChecksColumn';
import { FilesColumn } from './files/FilesColumn';
import { SearchColumn } from './files/SearchColumn';
import { GitPanel } from './git/GitPanel';

/** What a panel was opened on: the page or the file to show, the bot's item, what to search for. */
export type PanelTarget = {
  browserTarget?: BrowserTarget;
  botTarget?: { item: string };
  searchTarget?: FileAsked;
};

/** What says whether a session can show a panel. */
type PanelFacts = {
  row: TreeRow;
  /** It coordinates tasks, so it has a Crew before it has any worker. */
  coordinates: boolean;
  /** The bot it belongs to. */
  bot?: Bot;
  /** Its Logs stream and actions, while its project shows the Logs panel. */
  logs?: LogsActions;
  /** Its branch's open pull request. */
  pr: BranchPr | undefined;
};

/** What a panel's content is drawn from. */
export type PanelContext = Omit<PanelFacts, 'coordinates' | 'bot'> & {
  rows?: readonly TreeRow[];
  target: PanelTarget;
  /** The Crew panel's Send and Stop. */
  crew: CrewActions;
  /** Puts a prompt in the selected session's empty chat composer, while it shows one. */
  suggest?: (text: string) => boolean;
  /** Opens a rule's run beside its bot's chat, or that chat. */
  openRun?: OpenRun;
  /** The run shown in place of the selected session's chat, by its id. */
  shownRun?: string;
  /** Shows another panel of the same session. */
  show: (panel: SidePanelId) => void;
  /** Shows Search on a text or a folder. */
  search: (asked: FileAsked) => void;
  /** The file its area shows. */
  file?: FileTab;
  /** The pane is over the whole session area. */
  full: boolean;
  /** A menu of the pane is open over the content, which a native view would hide. */
  covered: boolean;
};

type Entry = {
  id: string;
  label: string;
  /** Where it shows: in the column, or as a tab of the file area under the name `tab`. */
  place: 'column' | 'area';
  tab?: string;
  icon: LucideIcon;
  shortcut: string;
  /** Its name and picture when they are the session's own. */
  face?: (facts: PanelFacts) => { label: string; picture: ReactNode } | undefined;
  available: (facts: PanelFacts) => boolean;
  /** Something new to see in it, in words; its button wears a dot. */
  alert?: (facts: PanelFacts) => string | undefined;
  render: (context: PanelContext) => ReactNode;
  /** Lets go of what it holds outside the page, once it is closed for `session`. */
  closed?: (session: string, platform: Platform) => void;
};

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
    available: ({ row }) => Boolean(projectOf(row) && branchOf(row)),
    alert: ({ pr }) => (pr?.failing ? 'a check fails' : undefined),
    render: ({ row }) => {
      const project = projectOf(row);
      const branch = branchOf(row);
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
] as const satisfies readonly (Entry & { id: SidePanelId })[];

export type SidePanelId =
  | 'bot'
  | 'shared'
  | 'files'
  | 'search'
  | 'git'
  | 'diff'
  | 'checks'
  | 'crew'
  | 'browser'
  | 'logs';
export type SidePanel = Entry & { id: SidePanelId };
export const SIDE_PANELS: readonly SidePanel[] = PANELS;
export const panelOf = (id: SidePanelId) =>
  SIDE_PANELS.find((panel) => panel.id === id) as SidePanel;
/** A panel as the switch and the menu list it, by its own name and picture. */
export type ListedPanel = SidePanel & { picture?: ReactNode };
