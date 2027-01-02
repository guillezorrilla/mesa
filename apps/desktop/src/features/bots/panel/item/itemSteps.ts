/** Where an open item is in the list it was opened from, and the way to the ones beside it. */
export type ItemSteps = {
  at: number;
  count: number;
  previous?: () => void;
  next?: () => void;
};

/** The steps from the one of `list` that `is` open; none when it is not of a list, or alone in it. */
export function itemSteps<T>(
  list: readonly T[],
  is: (each: T) => boolean,
  open: (to: T) => void,
): ItemSteps | undefined {
  const at = list.findIndex(is);
  if (at < 0 || list.length < 2) return undefined;
  const to = (index: number) => {
    const each = list[index];
    return each === undefined ? undefined : () => open(each);
  };
  return { at, count: list.length, previous: to(at - 1), next: to(at + 1) };
}
