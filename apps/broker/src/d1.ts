/** The part of D1's API the stores use, so the broker needs no Cloudflare types. */
export type D1 = {
  prepare: (sql: string) => { bind: (...values: unknown[]) => unknown };
  batch: (statements: unknown[]) => Promise<{ results?: Record<string, unknown>[] }[]>;
};
