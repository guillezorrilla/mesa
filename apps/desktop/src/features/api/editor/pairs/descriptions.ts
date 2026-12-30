// Reserve exact matches first so inserting a duplicate cannot steal the next row's description.
export function descriptions<T extends { description: string; enabled: boolean }>(
  previous: T[],
  next: T[],
  key: (row: T) => string,
  exact: (row: T) => string,
) {
  const unused = new Set(previous);
  const matches = new Map<T, T>();
  const same = (row: T) => String(row.enabled) + exact(row);
  // Pin unchanged positions only for groups that gained or lost copies. Reorders use FIFO.
  if (previous.length === next.length) {
    const delta = new Map<string, number>();
    for (const id of previous.map(same)) delta.set(id, (delta.get(id) ?? 0) - 1);
    for (const id of next.map(same)) delta.set(id, (delta.get(id) ?? 0) + 1);
    next.forEach((row, index) => {
      const original = previous[index];
      const id = same(row);
      if (original && delta.get(id) && same(original) === id) {
        unused.delete(original);
        matches.set(row, original);
      }
    });
  }
  for (const identify of [same, exact, key]) {
    const groups = new Map<string, T[]>();
    for (const row of [...unused].reverse()) {
      const id = identify(row);
      const group = groups.get(id) ?? [];
      group.push(row);
      groups.set(id, group);
    }
    for (const row of next) {
      if (matches.has(row)) continue;
      const original = groups.get(identify(row))?.pop();
      if (original) {
        unused.delete(original);
        matches.set(row, original);
      }
    }
  }
  return next.map((row, index) => {
    const original = previous[index];
    if (!matches.has(row) && previous.length === next.length && original && unused.has(original))
      return { ...row, description: original.description };
    return {
      ...row,
      description: matches.get(row)?.description ?? row.description,
    };
  });
}
