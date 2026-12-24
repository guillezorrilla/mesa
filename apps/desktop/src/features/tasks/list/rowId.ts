type Ticketed = { id: string; site?: string };

/** What tells `ticket` from every other row: two sites can each have a TIDE-1. */
export const rowId = ({ id, site }: Ticketed) => (site ? `${id}@${site}` : id);

/** The row or card on the screen whose rowId is `id`. */
export const ticketRow = (id: string | undefined) =>
  [...document.querySelectorAll<HTMLElement>('[data-ticket]')].find(
    (row) => row.dataset.ticket === id,
  );
