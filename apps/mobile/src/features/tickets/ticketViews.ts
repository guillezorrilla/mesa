import type { PhoneTicket } from '@mesa/core/phone';
import { ALL } from '../../lib/keptChoice';
import { matchesText } from '../../lib/matchesText';
import { ticketOwner } from './ticketText';

/**
 * The view choices over a project's tickets: All first, then each
 * followed view with how many tickets it lists; none with fewer than two views, or from a Mac
 * that does not say which views list a ticket.
 */
export function viewChoices(views: readonly { name: string }[], tickets: readonly PhoneTicket[]) {
  if (views.length < 2 || !tickets.every((t) => t.views)) return [];
  return [
    { value: ALL, label: 'All views', count: tickets.length },
    ...views.map((v) => ({
      value: v.name,
      label: v.name,
      count: tickets.filter((t) => t.views?.includes(v.name)).length,
    })),
  ];
}

/** Search only within the selected view, including the displayed and original owner names. */
export const inView = (tickets: readonly PhoneTicket[], view: string, query = '') =>
  tickets.filter(
    (t) =>
      (view === ALL || t.views?.includes(view)) &&
      matchesText(query, t.key, t.summary, t.assignee, ticketOwner(t)),
  );
