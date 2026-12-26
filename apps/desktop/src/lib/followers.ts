/** Those told of each change to something kept outside React: `follow` is for useSyncExternalStore. */
export function followers() {
  const all = new Set<() => void>();
  return {
    follow: (told: () => void) => {
      all.add(told);
      return () => void all.delete(told);
    },
    tell: () => {
      for (const told of all) told();
    },
  };
}
