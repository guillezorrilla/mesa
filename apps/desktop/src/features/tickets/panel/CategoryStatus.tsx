import { StatusIcon } from '../StatusIcon';
import type { PanelTicket } from './ticketFields';

/** A ticket's status in its panel (Jira's, Linear's): the shared status icon, then its name. */
export function CategoryStatus({ ticket }: { ticket: PanelTicket }) {
  return (
    <>
      <StatusIcon category={ticket.category} />
      {ticket.status}
    </>
  );
}
