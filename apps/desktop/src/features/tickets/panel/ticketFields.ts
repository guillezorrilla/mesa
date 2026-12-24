import type { ListedTicket, ProviderId } from '@mesa/core';
import type { TicketDetail } from '@/lib/client/sources/tickets';

/** A session on a ticket; its state is null where it did not read. */
export type TicketSession = ListedTicket['sessions'][number];

/** What a tracker's panel fields get: the listed ticket, and its panel read once it arrives. */
export type TicketFieldsProps<K extends ProviderId = ProviderId> = {
  ticket: ListedTicket;
  detail: Extract<TicketDetail, { provider: K }> | undefined;
};
