import { slugify, wordSlug } from '../lib/slug.js';
import { itemIdOfKey } from '../sources/items.js';

/** The ways a session on a ticket starts (CONTEXT.md, Ticket start), each with its prompt in Rust core (tickets/start.rs). */
export type TicketStart = 'session' | 'investigate' | 'goal';

/**
 * The branch a ticket's work is on: its key in lowercase, such as hb-219, or issue-<number> for
 * an issue numbered in its repo (GitHub's owner/repo#12, imported as owner/repo/12).
 */
const branchOf = (key: string) => {
  const issue = /[#/](\d+)$/.exec(key)?.[1];
  return issue ? `issue-${issue}` : key.toLowerCase();
};

/** How long a session's branch on a ticket may be, its key included. */
const BRANCH_CHARS = 50;

/**
 * The branch a session started on a ticket works on: branchOf(key), then its title's words, cut
 * at a word within BRANCH_CHARS (wordSlug, as its session's name is): har-219-berth-schedule-export.
 * An imported title leads with its key (`HAR-219: summary`, `owner/repo#12: summary`), dropped
 * here, so the app's summary and a session's `from.title` name one branch.
 */
export const ticketBranch = (key: string, title: string) => {
  const own = slugify(branchOf(key));
  const sep = title.indexOf(': ');
  const keyed = sep > 0 && itemIdOfKey(title.slice(0, sep)) === itemIdOfKey(key);
  const cut = wordSlug(`${own} ${keyed ? title.slice(sep + 2) : title}`, BRANCH_CHARS);
  return cut.length > own.length ? cut : own;
};
