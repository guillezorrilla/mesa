/** A text file as Expo's `File` is: the app's own on the phone, one in memory in tests. */
export type TextFile = {
  readonly exists: boolean;
  textSync: () => string;
  create: () => void;
  writeSync: (text: string) => void;
  delete: () => void;
};

/**
 * A value kept as JSON in `file`: read once (`empty` when there is none), written on each change
 * unless it is over `maxBytes` (then no file is left), with listeners for useSyncExternalStore.
 */
export function keptFile<T>(
  file: TextFile,
  parse: (text: string) => T,
  empty: T,
  maxBytes = Number.POSITIVE_INFINITY,
) {
  let value = file.exists ? parse(file.textSync()) : empty;
  const listeners = new Set<() => void>();
  const hold = (next: T) => {
    value = next;
    for (const listener of listeners) listener();
  };
  const erase = () => {
    if (file.exists) file.delete();
  };
  return {
    get: () => value,
    set(next: T) {
      const text = JSON.stringify(next);
      if (new TextEncoder().encode(text).length > maxBytes) {
        hold(empty);
        return erase();
      }
      hold(next);
      if (!file.exists) file.create();
      file.writeSync(text);
    },
    /** Back to `empty`, with the file gone. */
    remove() {
      hold(empty);
      erase();
    },
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
  };
}
