import { type PhoneRow, projectLabel, type UpdateMessage } from '@mesa/core/phone';
import { rowTitle } from './rowTitle';

/** `mac` keeps one paired Mac's rows (its pairing id); none keeps every Mac's. */
export type RowFilter = { query: string; project?: string; mac?: string; unreadOnly: boolean };

/**
 * `filter` with only what the pickers still offer: a kept project or Mac that is gone would hide
 * every row with nothing to lift it. A Mac is offered only with several paired.
 */
export const offeredFilter = (
  filter: RowFilter,
  projects: readonly string[],
  macs: readonly { id: string }[],
): RowFilter => ({
  ...filter,
  project: filter.project && projects.includes(filter.project) ? filter.project : undefined,
  mac: macs.length > 1 && macs.some((m) => m.id === filter.mac) ? filter.mac : undefined,
});

/** A row, or an open gate, with the pairing of the Mac it came from. */
export type OnMac<T> = T & { mac: string };

/**
 * One Mac's rows as last listed and when; when that ask went unanswered, the last rows kept and
 * when the Mac was last heard.
 */
export type Listing = {
  mac: string;
  rows: PhoneRow[];
  at: number;
  offline?: { heardAt?: number };
  /** When the rows were listed, for ones kept from before this run of the app. */
  keptAt?: number;
};
export type MacUpdate = OnMac<UpdateMessage & { at: number }>;

/**
 * The listing with each update applied in order: changed rows in place, gone ids out, new ones
 * in, then the Mac's attention order when the update gives one (a mark made here gives none).
 */
export function applyUpdates(rows: readonly PhoneRow[], updates: readonly UpdateMessage[]) {
  let out = [...rows];
  for (const update of updates) {
    const changed = new Map(update.rows.map((row) => [row.id, row]));
    const gone = new Set(update.gone);
    out = out.filter((row) => !gone.has(row.id)).map((row) => changed.get(row.id) ?? row);
    const known = new Set(out.map((row) => row.id));
    out.push(...update.rows.filter((row) => !known.has(row.id)));
    if (!update.order.length) continue;
    const rank = new Map(update.order.map((id, index) => [id, index]));
    const last = update.order.length;
    out.sort((a, b) => (rank.get(a.id) ?? last) - (rank.get(b.id) ?? last));
  }
  return out;
}

/**
 * Every Mac's rows as one list, in pairing order: each listing with the updates its Mac pushed
 * after it (applyUpdates), each row naming its Mac.
 */
export function mergeListings(listings: readonly Listing[], updates: readonly MacUpdate[]) {
  return listings.flatMap((listing) =>
    applyUpdates(
      listing.rows,
      updates.filter((update) => update.mac === listing.mac && update.at > listing.at),
    ).map((row) => ({ ...row, mac: listing.mac })),
  );
}

/**
 * Whether a filter keeps a row: the query in its title, its project or what a waiting one asks,
 * the project, the Mac, unread only.
 */
export function matchesFilter(row: PhoneRow & { mac?: string }, filter: RowFilter) {
  const query = filter.query.trim().toLowerCase();
  const text = [row.title, rowTitle(row.title), row.project && projectLabel(row.project), row.ask];
  return (
    (!query || text.join(' ').toLowerCase().includes(query)) &&
    (!filter.project || row.project === filter.project) &&
    (!filter.mac || row.mac === filter.mac) &&
    (!filter.unreadOnly || row.unread)
  );
}

/** The projects the rows name, by their label, each with how many rows it has on `mac`, or on all. */
export function projectChoices(rows: readonly (PhoneRow & { mac?: string })[], mac?: string) {
  const counts = new Map<string, number>();
  for (const row of rows)
    if (row.project)
      counts.set(row.project, (counts.get(row.project) ?? 0) + (!mac || row.mac === mac ? 1 : 0));
  return [...counts]
    .map(([value, count]) => ({ value, label: projectLabel(value), count }))
    .sort((a, b) => a.label.localeCompare(b.label));
}

/** Where a row's session runs, as its row says it: its project in words, and its Mac among several. */
export const placeOf = (project: string | null, mac?: string) => {
  const name = project && projectLabel(project);
  if (!mac) return name ? [name] : [];
  return [name ? `${name} on ${mac}` : mac];
};
