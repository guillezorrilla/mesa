import type { SourceId } from '../sources/sources.js';
import type { ProviderTicket } from './provider.js';
import type { ProviderId } from './providers.js';

export type { ViewInput } from './providers.js';

/** A ticket of a project's followed views: the views that list it and the live sessions from it. */
export type Ticket = ProviderTicket & {
  /** Its id across providers, such as jira:LC-12. */
  id: string;
  provider: ProviderId;
  /** Assigned to the signed-in person. */
  mine: boolean;
  views: string[];
  sessions: { id: string; project: string }[];
};

/** A followed view as the tab shows it: what it reads now, or why it lists nothing. */
export type FollowedView = {
  name: string;
  describe: string;
  /** A board view's sprints this read. */
  sprints?: string[];
  /** Why it lists nothing that is not an error: a board with no active sprint. */
  note?: string;
  error?: string;
  /** Reconnecting this source fixes the error. */
  connect?: SourceId;
};
