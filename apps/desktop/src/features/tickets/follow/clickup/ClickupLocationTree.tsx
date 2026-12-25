import type { ClickupWorkspace } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { ChevronRight, Folder, List } from 'lucide-react';
import { useState } from 'react';
import { Input } from '@/components/ui/input';
import { useToggleSet } from '@/lib/useToggleSet';
import { cn } from '@/lib/utils';
import { clickupHex } from '../../clickup/clickupHex';
import {
  type ClickupLocation,
  firstPath,
  keyOf,
  lists,
  locationOf,
  matching,
  type Node,
  nodesOf,
} from './clickupLocations';

/**
 * ClickUp's Follow dialog Location step: each Workspace's Spaces, Folders and Lists as a tree
 * with a search, open on the first List; a Space or Folder follows every List inside it.
 */
export function ClickupLocationTree(props: {
  workspaces: readonly ClickupWorkspace[];
  picked: ClickupLocation | undefined;
  onPick: (location: ClickupLocation) => void;
}) {
  const { picked, onPick } = props;
  const trees = nodesOf(props.workspaces);
  const [open, toggle] = useToggleSet(() => firstPath(trees).slice(0, -1).map(keyOf));
  const [search, setSearch] = useState('');
  const words = search.trim().toLowerCase();
  const row = (node: Node, depth: number) => {
    const key = keyOf(node);
    const expanded = node.children.length > 0 && (Boolean(words) || open.has(key));
    const selected = picked !== undefined && keyOf(picked) === key;
    return (
      <div key={key}>
        <div
          role="treeitem"
          tabIndex={-1}
          aria-selected={selected}
          aria-expanded={node.children.length ? expanded : undefined}
          className={cn(
            'flex items-center gap-1.5 rounded-md py-1 pr-2 text-sm hover:bg-accent/60',
            selected && 'bg-picked hover:bg-picked shadow-[inset_2px_0_0_var(--tracker-clickup)]',
          )}
          style={{ paddingLeft: `${8 + depth * 18}px` }}
        >
          {node.children.length ? (
            <button
              type="button"
              aria-label={`${expanded ? 'Collapse' : 'Expand'} ${node.name}`}
              className="grid size-4 place-items-center rounded text-muted-foreground hover:bg-muted"
              onClick={() => toggle(key)}
            >
              <ChevronRight
                aria-hidden
                className={cn('size-3 transition-transform', expanded && 'rotate-90')}
              />
            </button>
          ) : (
            <span className="size-4" />
          )}
          <button
            type="button"
            data-testid="clickup-node"
            className="flex min-w-0 flex-1 items-center gap-1.5 text-left"
            onClick={() => onPick(locationOf(node))}
          >
            {node.kind === 'space' ? (
              <span
                aria-hidden
                style={{ backgroundColor: clickupHex(node.color) }}
                className={cn(
                  'grid size-[18px] shrink-0 place-items-center rounded-[5px] bg-tracker-clickup text-[10px] font-semibold',
                  clickupHex(node.color) ? 'text-white' : 'text-background',
                )}
              >
                {node.name[0]?.toUpperCase()}
              </span>
            ) : node.kind === 'folder' ? (
              <Folder aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
            ) : (
              <List aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
            )}
            <span className="truncate">{node.name}</span>
            {node.kind !== 'list' && (
              <span className="ml-1 text-[11px] text-muted-foreground">{node.kind}</span>
            )}
            <span className="ml-auto text-xs text-muted-foreground tabular-nums">
              {node.kind === 'list' ? node.tasks : counted(lists(node), 'List')}
            </span>
          </button>
        </div>
        {expanded && node.children.map((child) => row(child, depth + 1))}
      </div>
    );
  };
  const shown = trees.map((t) => ({ ...t, nodes: matching(t.nodes, words) }));
  return (
    <div className="grid gap-1.5">
      <Input
        type="search"
        placeholder="Search Spaces, Folders and Lists"
        aria-label="Search Spaces, Folders and Lists"
        value={search}
        onChange={(event) => setSearch(event.target.value)}
      />
      <div
        role="tree"
        aria-label="Spaces, Folders and Lists"
        className="max-h-56 overflow-auto rounded-lg border p-1"
      >
        {shown.map((tree) => (
          <div key={tree.name}>
            {shown.length > 1 && (
              <p className="px-2 pt-1.5 pb-1 text-xs text-muted-foreground">{tree.name}</p>
            )}
            {tree.nodes.map((node) => row(node, 0))}
          </div>
        ))}
        {shown.every((t) => !t.nodes.length) && (
          <p className="px-3 py-2 text-sm text-muted-foreground">
            {words ? 'Nothing matches.' : 'No Spaces yet.'}
          </p>
        )}
      </div>
      <span className="text-xs text-muted-foreground">
        A Space or Folder follows every List inside it.
      </span>
    </div>
  );
}
