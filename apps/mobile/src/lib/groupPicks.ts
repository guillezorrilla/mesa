type GroupPicks = {
  filter: string;
  normal: ReadonlyMap<string, boolean>;
  found: ReadonlyMap<string, boolean>;
};

/** Folding a search result lasts until the filter changes. Normal folds survive searches. */
export function groupPicks(criteria: object, last?: GroupPicks): GroupPicks {
  const filter = JSON.stringify(criteria);
  return last?.filter === filter
    ? last
    : { filter, normal: last?.normal ?? new Map(), found: new Map() };
}
