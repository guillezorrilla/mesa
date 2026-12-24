import type { ProviderId, SessionState, Ticket } from '@mesa/core';
import type { TicketDetail } from '@/lib/client/sources/tickets';

/** A session on a ticket; its state is unknown where the list does not say it. */
export type TicketSession = Ticket['sessions'][number] & {
  state?: SessionState | null | undefined;
};

/** A ticket as its panel shows it, from a project's list or from every tracker's. */
export type PanelTicket = Omit<Ticket, 'views' | 'sessions'> & { sessions: TicketSession[] };

/**
 * What a tracker's panel fields get: the listed ticket, its panel read once it arrives (its own
 * provider's), and its sprints.
 */
export type TicketFieldsProps<K extends ProviderId = ProviderId> = {
  ticket: PanelTicket;
  detail: Extract<TicketDetail, { provider: K }> | undefined;
  /** The sprints it is listed in. */
  sprints: string[];
};
