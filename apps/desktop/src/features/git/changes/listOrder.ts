import { diffTree, treeOrder } from '../diff/fileList/diffTree';
import type { GitEntry, GitSection } from './gitChanges';

/** A section's entries by path, as its flat list shows them. */
export const byPath = (entries: readonly GitEntry[]) =>
  [...entries].sort((a, b) => a.path.localeCompare(b.path));

/** Every entry in the order the list shows it, in folders (`tree`) or flat. */
export const listOrder = (sections: readonly GitSection[], tree: boolean) =>
  sections.flatMap(({ entries }) => (tree ? treeOrder(diffTree(entries)) : byPath(entries)));
