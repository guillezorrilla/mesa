/** A scoped note and its passage. Both the file line and the line in vault.read's body start at 1. */
export type Source = {
  id: string;
  title: string;
  excerpt: string;
  line: number;
  bodyLine: number;
  modified: string;
  shared: string[];
};
