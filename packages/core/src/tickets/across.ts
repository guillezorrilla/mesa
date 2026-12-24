import type { SessionState } from '../sessions/record/states.js';
import type { SourceId } from '../sources/sources.js';
import type { ProviderTicket } from './provider.js';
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
};

/** A ticket's sprint or epic, by the tracker's id. */
export type TicketGroup = { id: string; name: string };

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
  /** The live sessions started from it; a null state did not read. */
  sessions: { id: string; project: string; state: SessionState | null }[];
};

/** Why a tracker lists nothing, or not everything; the others still list. */
type TrackerProblem = {
  error?: string;
  /** Connecting this source fixes the error. */
  connect?: SourceId;
};

/** One tracker's part of the list. */
export type TrackerTickets = TrackerProblem & {
  tracker: ProviderId;
  /** It has more tickets than these; `next` is the cursor that reads them. */
  more: boolean;
  next: string | null;
  /** A saved board view's sprints this read, or why it lists nothing that is not an error. */
  sprints?: string[];
  note?: string;
};

/** One tracker's scopes; with `more`, a search finds the rest. */
export type TrackerScopes = TrackerProblem & {
  tracker: ProviderId;
  scopes: TicketScope[];
  more: boolean;
};
