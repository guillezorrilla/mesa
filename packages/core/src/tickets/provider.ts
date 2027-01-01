// What every ticket provider (Jira, and the trackers after it) gives Tasks (CONTEXT.md, Ticket
// view). The rows live in providers.ts.

/**
 * A status's shared category, which Tasks groups by: new (to do), indeterminate (in
 * progress), or done. Jira's own keys; every provider maps its statuses onto them.
 */
export type TicketCategory = 'new' | 'indeterminate' | 'done';

/** A ticket as a provider lists it, before Tasks adds whose it is and its sessions. */
export type ProviderTicket = {
  /** The provider's own id, such as LC-12 or owner/repo#12. */
  key: string;
  summary: string;
  status: string;
  /** The status by the tracker's own id, which its board's columns name it by. */
  statusId?: string;
  category: TicketCategory;
  /** The status's own color, hex, where a provider gives one (ClickUp). */
  color?: string;
  priority?: string;
  assignee?: string;
  /** The assignee's account id in the provider, which says whether the ticket is the person's. */
  assigneeId?: string;
  /** Every assignee, where a provider allows several (GitHub); `assignee` is the first. */
  assignees?: { id: string; name: string }[];
  /** The task it is a subtask of, by the provider's id, where a provider has subtasks (ClickUp). */
  parent?: string;
  url: string;
  /** The Atlassian site it is on (Jira). */
  site?: string;
};
