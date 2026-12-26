/** Files in memory, shaped as Expo's `File`, for the tests of what the phone keeps. */
export function memoryFiles(texts = new Map<string, string>()) {
  return {
    names: () => [...texts.keys()].sort(),
    open: (name: string) => ({
      get exists() {
        return texts.has(name);
      },
      textSync: () => texts.get(name) ?? '',
      create: () => void texts.set(name, ''),
      writeSync: (text: string) => void texts.set(name, text),
      delete: () => void texts.delete(name),
    }),
  };
}
