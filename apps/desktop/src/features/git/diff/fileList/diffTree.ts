import { nameOf } from '../../changes/gitChanges';

type Placed = { path: string };
export type DiffTreeNode<T extends Placed> =
  | { kind: 'folder'; path: string; name: string; children: DiffTreeNode<T>[] }
  | { kind: 'file'; file: T };

type Folder<T> = { folders: Map<string, Folder<T>>; files: T[] };

/**
 * A patch's files as a folder tree: in each folder its subfolders, then its files, each by name.
 * A folder holding only one subfolder is merged into it, as `src/features/git`.
 */
export function diffTree<T extends Placed>(files: readonly T[]): DiffTreeNode<T>[] {
  const root: Folder<T> = { folders: new Map(), files: [] };
  for (const file of files) {
    let folder = root;
    for (const part of file.path.split('/').slice(0, -1)) {
      const next = folder.folders.get(part) ?? { folders: new Map(), files: [] };
      folder.folders.set(part, next);
      folder = next;
    }
    folder.files.push(file);
  }
  const nodes = (folder: Folder<T>, parent: string): DiffTreeNode<T>[] => [
    ...[...folder.folders]
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([part, sub]): DiffTreeNode<T> => {
        let name = part;
        let inner = sub;
        while (!inner.files.length && inner.folders.size === 1) {
          // Its one subfolder.
          for (const [child, next] of inner.folders) {
            name = `${name}/${child}`;
            inner = next;
          }
        }
        const path = `${parent}${name}`;
        return { kind: 'folder', path, name, children: nodes(inner, `${path}/`) };
      }),
    ...folder.files
      .slice()
      .sort((a, b) => nameOf(a.path).localeCompare(nameOf(b.path)))
      .map((file): DiffTreeNode<T> => ({ kind: 'file', file })),
  ];
  return nodes(root, '');
}

/** The files in the order the tree shows them. */
export const treeOrder = <T extends Placed>(nodes: readonly DiffTreeNode<T>[]): T[] =>
  nodes.flatMap((node) => (node.kind === 'file' ? [node.file] : treeOrder(node.children)));
