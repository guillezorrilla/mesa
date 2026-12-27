import type { PhoneTicket, PhoneTicketDetail } from '@mesa/core/phone';

const live = (n: number) => (n ? `${n} live session${n === 1 ? '' : 's'}` : undefined);

export const ticketOwner = (t: PhoneTicket) => (t.mine ? 'You' : t.assignee || 'Unassigned');

/** Spoken detail includes the full live session count. */
export function ticketDetail(t: PhoneTicket) {
  return [ticketOwner(t), live(t.sessions.length)].filter(Boolean).join(' · ');
}

/** Who a ticket's panel says it is with. */
export function assigneesText(t: Pick<PhoneTicketDetail, 'assignees' | 'mine'>) {
  if (!t.assignees.length) return 'Unassigned';
  return `${t.assignees.join(', ')}${t.mine ? ' (you)' : ''}`;
}

/** The ticket as a session started from it names it: its key, then its summary. */
export const ticketTitle = (t: Pick<PhoneTicket, 'key' | 'summary'>) => `${t.key}: ${t.summary}`;

/** An empty view may have its own explanation, such as no active sprint. */
export function noTicketsText(
  views: readonly { name: string; note?: string }[],
  current: string,
  searchMiss: boolean,
) {
  if (searchMiss) return 'No matching tickets.';
  if (current) return views.find((v) => v.name === current)?.note ?? 'No tickets in this view.';
  return views.length
    ? 'No tickets in the views this project follows.'
    : 'This project follows no ticket views. Follow one in Mesa on your Mac.';
}
