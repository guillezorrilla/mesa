import type { TextFile } from './keptFile';

/** Files in memory, for the tests of what the phone keeps. */
export function memoryFiles(texts = new Map<string, string>()) {
  return {
    names: () => [...texts.keys()].sort(),
    open: (name: string): TextFile => ({
      get exists() {
        return texts.has(name);
      },
      textSync: () => texts.get(name) ?? '',
      create: () => void texts.set(name, ''),
      writeSync: (text) => void texts.set(name, text),
      delete: () => void texts.delete(name),
    }),
  };
}
