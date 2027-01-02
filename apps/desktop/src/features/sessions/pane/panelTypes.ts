import type { Bot, TreeRow } from '@mesa/core';
import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import type { BotTarget } from '@/features/bots/panel/BotPanel';
import type { OpenRun } from '@/features/bots/panel/chats/ChatsTab';
import type { FileAsked } from '@/features/files/search/useFileSearch';
import type { FileTab } from '@/features/files/tabs/tab';
import type { CheckoutWork } from '@/features/git/branch/useCheckoutBranch';
import type { LogsActions } from '@/features/logs/local/useSessionLogs';
import type { BranchPr } from '@/features/prs/checks/useBranchPr';
import type { Platform } from '@/lib/bridge/platform';
import type { CrewActions } from '../crew/CrewPanel';
import type { BrowserTarget } from '../review/browser/BrowserPanel';

export type SidePanelId =
  | 'tools'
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

/** What a panel was opened on: the page or the file to show, the bot's item, what to search for. */
export type PanelTarget = {
  browserTarget?: BrowserTarget;
  botTarget?: BotTarget;
  searchTarget?: FileAsked;
};

/** What a panel's icon wears: a count, or a dot at 0, and the words for it. */
export type PanelMark = { count: number; says: string };

/** What says whether a session can show a panel. */
export type PanelFacts = {
  chat?: boolean;
  row: TreeRow;
  /** It coordinates tasks, so it has a Crew before it has any worker. */
  coordinates: boolean;
  /** The bot it belongs to. */
  bot?: Bot;
  /** Its Logs stream and actions, while its project shows the Logs panel. */
  logs?: LogsActions;
  /** The branch its checkout is on. */
  branch: string | undefined;
  /** That branch's open pull request. */
  pr: BranchPr | undefined;
  /** The work in its checkout, once it is read. */
  work?: CheckoutWork | undefined;
};

/** What a panel's content is drawn from. */
export type PanelContext = Omit<PanelFacts, 'coordinates' | 'bot'> & {
  toolsHost?: (node: HTMLDivElement | null) => void;
  onChat?: () => void;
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

/** One panel: what it is called, where it shows, and what draws it. */
export type SidePanel = {
  id: SidePanelId;
  label: string;
  /** Where it shows: in the column, or as a tab of the file area. */
  place: 'column' | 'area';
  icon: LucideIcon;
  shortcut: string;
  /** Its name and picture when they are the session's own. */
  face?: (facts: PanelFacts) => { label: string; picture: ReactNode } | undefined;
  available: (facts: PanelFacts) => boolean;
  /** Something new to see in it, in words; its button wears a dot. */
  alert?: (facts: PanelFacts) => string | undefined;
  /** How much waits in it, on its icon. */
  mark?: (facts: PanelFacts) => PanelMark | undefined;
  render: (context: PanelContext) => ReactNode;
  /** Lets go of what it holds outside the page, once it is closed for `session`. */
  closed?: (session: string, platform: Platform) => void;
};

/** A panel as the switch and the menu list it, by its own name and picture. */
export type ListedPanel = SidePanel & {
  picture?: ReactNode;
  marked?: PanelMark | undefined;
};
