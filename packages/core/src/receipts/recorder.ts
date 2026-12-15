/** The action's result, its optional knowledge entry, and any operational warning. */
export type Recorded<T> = {
  result: T;
  receipt: { id: string; path: string } | null;
  warning?: string;
};
