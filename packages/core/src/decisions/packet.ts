/** A scoped note and its passage. Both the file line and the line in vault.read's body start at 1. */
export type Source = {
  id: string;
  title: string;
  excerpt: string;
  // Older remote CLIs send just the ID, title and excerpt.
  line?: number;
  bodyLine?: number;
  modified?: string;
  shared?: string[];
  /** Locally matched query term and its related word. */
  related?: string;
};
