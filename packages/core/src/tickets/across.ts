import type { SessionState } from '../sessions/record/states.js';
import type { SourceId } from '../sources/sources.js';
import type { ProviderTicket, TicketCategory } from './provider.js';
import type { ProviderId } from './providers.js';

// What `mesa tickets` with no project and `mesa tickets scopes` print: every tracker in one list.

/** Where a tracker keeps tickets (CONTEXT.md, Tracker scope). */
export type TicketScope = {
  /** Stable across renames of a Jira project, Space or team, such as jira:<site id>/<project id>. */
  id: string;
  name: string;
  /** A Jira project's or a Linear team's key. */
  key?: string;
  /** The name of its Atlassian site or ClickUp Workspace. */
  site?: string;
  /**
   * What it is, when it is inside another scope. A board is its team's sprint now, whichever that
   * is; a cycle is the team's current or next one.
   */
  kind?: 'board' | 'sprint' | 'cycle' | 'project' | 'folder' | 'list';
  /** The id of the Folder a ClickUp List is in. */
  parent?: string;
};

/** A ticket's sprint or epic, by the tracker's id. */
type TicketGroup = { id: string; name: string };

/** A ticket in the list of every tracker. */
export type ListedTicket = ProviderTicket & {
  /** Its id across providers, such as jira:LC-12. */
  id: string;
  provider: ProviderId;
  /** Assigned to the signed-in person. */
  mine: boolean;
  scope: TicketScope;
  /** Jira's sprint or Linear's cycle; null when in none, and always for GitHub and ClickUp. */
  sprint: TicketGroup | null;
  /** Jira's epic, Linear's project or ClickUp's List; null when in none, and always for GitHub. */
  epic: TicketGroup | null;
  /** GitHub's milestone, when in one. */
  milestone?: TicketGroup;
  /** The live sessions started from it, and a bot's chats it was given in; a null state did not read. */
  sessions: { id: string; project: string; bot?: string; state: SessionState | null }[];
};

/** Why a tracker lists nothing, or not everything; the others still list. */
type TrackerProblem = {
  error?: string;
  /** Connecting this source fixes the error. */
  connect?: SourceId;
};

/**
 * A column of a board as its tracker sets it up: the statuses it holds, by the tracker's id
 * (`statusId`). One that is a status itself has that one's category and color; a Jira board's has
 * neither, as it may hold several or none.
 */
export type TrackerColumn = {
  name: string;
  statuses: string[];
  category?: TicketCategory;
  color?: string;
};

/** One tracker's part of the list. */
export type TrackerTickets = TrackerProblem & {
  tracker: ProviderId;
  /** It has more tickets than these. `next` reads them, and asks again for what failed. */
  more: boolean;
  next: string | null;
  /** A saved board view's sprints this read, or why it lists nothing that is not an error. */
  sprints?: string[];
  note?: string;
  /**
   * The view's own columns, in order, with the first page of one tracker alone; absent when it has
   * none for what was asked, or they did not read.
   */
  columns?: TrackerColumn[];
};

/** One tracker's scopes; with `more` there are others, which a search finds in Jira alone. */
export type TrackerScopes = TrackerProblem & {
  tracker: ProviderId;
  scopes: TicketScope[];
  more: boolean;
};
