import { type ReactNode, useState } from 'react';
import { TreeFolderRow } from '@/components/lists/TreeFolderRow';
import { useToggleSet } from '@/lib/useToggleSet';
import { type DiffTreeNode, treeOrder } from './diffTree';
import { treeRow } from './treeKeys';

/** A row's left padding at `depth`: a chevron's width a level, past the list's own 12px. */
const indent = (depth: number) => 12 + depth * 14;
/** A folder's chevron is wider than what a file's row starts with: it starts this far left of it. */
const CHEVRON_SHIFT = 4;

/**
 * A folder tree (diffTree) of changed files as list items, each file as `renderFile` draws it. A
 * folder closes on a click; the file in view (`current`, its path) opens the folders it is in.
 */
export function PathTree<T extends { path: string }>(props: {
  tree: DiffTreeNode<T>[];
  current?: string | undefined;
  renderFile: (file: T, indent: number) => ReactNode;
  /** Shows every folder open, as for what a search found; those closed come back closed after. */
  allOpen?: boolean;
  /** What a closed folder's row says of the files inside. */
  closedNote?: (files: T[]) => ReactNode;
}) {
  const { current, renderFile } = props;
  const [closed, toggle, setClosed] = useToggleSet();
  // Set during render, not in an effect, so the list's focus effect finds the current file's row.
  const [shown, setShown] = useState(current);
  if (shown !== current) {
    setShown(current);
    const stillClosed = [...closed].filter((folder) => !current?.startsWith(`${folder}/`));
    if (stillClosed.length < closed.size) setClosed(new Set(stillClosed));
  }
  const items = (nodes: DiffTreeNode<T>[], depth: number) =>
    nodes.map((node) => {
      if (node.kind === 'file')
        return <li key={node.file.path}>{renderFile(node.file, indent(depth))}</li>;
      const expanded = props.allOpen || !closed.has(node.path);
      return (
        <li key={`${node.path}/`}>
          <TreeFolderRow
            name={node.name}
            expanded={expanded}
            indent={indent(depth) - CHEVRON_SHIFT}
            title={node.path}
            trailing={expanded ? undefined : props.closedNote?.(treeOrder(node.children))}
            className="py-1 pr-3 text-muted-foreground"
            onClick={() => toggle(node.path)}
            {...treeRow()}
          />
          {expanded && <ul>{items(node.children, depth + 1)}</ul>}
        </li>
      );
    });
  return <>{items(props.tree, 0)}</>;
}
