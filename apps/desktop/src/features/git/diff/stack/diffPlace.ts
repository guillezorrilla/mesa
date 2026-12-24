import type { DiffFile } from '../diffFiles';

/** Where a person is in a diff of many files: in one, and on one of its changes once stepped to. */
export type DiffPlace = { key: string; change?: number };

/** Every change next and previous stop at, in order; a file with no lines to show is one stop. */
export const stopsOf = (files: readonly DiffFile[]): DiffPlace[] =>
  files.flatMap(({ key, changes }) =>
    changes ? Array.from({ length: changes }, (_, change) => ({ key, change })) : [{ key }],
  );

/** The stop a place is on; -1 for a file nothing was stepped to in. */
export const stopAt = (stops: readonly DiffPlace[], place: DiffPlace | undefined) =>
  stops.findIndex((stop) => stop.key === place?.key && stop.change === place.change);

/** The last of `items`, in their order on the page, that is `passed`; few are asked, as each is measured. */
export function lastPassed<T>(items: readonly T[], passed: (item: T) => boolean) {
  let [from, to] = [0, items.length];
  while (from < to) {
    const middle = (from + to) >> 1;
    if (passed(items[middle] as T)) from = middle + 1;
    else to = middle;
  }
  return items[from - 1];
}

/** The stop `step` away from a place: from a file nothing was stepped to in, its first or the one before. */
export function nextStop(
  stops: readonly DiffPlace[],
  place: DiffPlace | undefined,
  step: -1 | 1,
  /** Every file in order, for a place in one that has no stops: a folded file. */
  order: readonly string[] = [],
): DiffPlace | undefined {
  const at = stopAt(stops, place);
  if (at >= 0) return stops[at + step];
  const first = stops.findIndex((stop) => stop.key === place?.key);
  if (!place) return step === 1 ? stops[0] : undefined;
  if (first < 0) {
    const from = order.indexOf(place.key);
    const past = stops.findIndex((stop) => order.indexOf(stop.key) > from);
    if (step === 1) return stops[past];
    return stops[(past < 0 ? stops.length : past) - 1];
  }
  return stops[step === 1 ? first : first - 1];
}
