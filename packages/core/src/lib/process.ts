/** Environment variables, passed in rather than read from `process.env`. */
export type Env = Readonly<Record<string, string | undefined>>;

/** One POSIX shell word, single-quoted. */
export const shellWord = (word: string) => `'${word.replaceAll("'", `'\\''`)}'`;
