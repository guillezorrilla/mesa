import type { ClickupList, ClickupWorkspace } from '@mesa/core';

/** A List, Folder or Space a ClickUp view follows, with what the view is named after and where it is. */
export type ClickupLocation = {
  workspace: string;
  kind: 'list' | 'folder' | 'space';
  id: string;
  name: string;
};

export type Node = ClickupLocation & {
  children: Node[];
  tasks?: number;
  color?: string;
  /** How many Lists it holds, before a search narrows its children. */
  lists?: number;
};

/** The workspaces as one tree of Spaces, Folders and Lists. */
export const nodesOf = (workspaces: readonly ClickupWorkspace[]) =>
  workspaces.map((w) => ({
    name: w.name,
    nodes: w.spaces.map(
      (s): Node => ({
        workspace: w.id,
        kind: 'space',
        id: s.id,
        name: s.name,
        ...(s.color ? { color: s.color } : {}),
        children: [
          ...s.folders.map(
            (f): Node => ({
              workspace: w.id,
              kind: 'folder',
              id: f.id,
              name: f.name,
              children: f.lists.map((l) => listNode(w.id, l)),
            }),
          ),
          ...s.lists.map((l) => listNode(w.id, l)),
        ],
      }),
    ),
  }));
const listNode = (workspace: string, l: ClickupList): Node => ({
  workspace,
  kind: 'list',
  id: l.id,
  name: l.name,
  children: [],
  ...(l.tasks === undefined ? {} : { tasks: l.tasks }),
});
export const lists = (node: Node): number =>
  node.lists ?? (node.kind === 'list' ? 1 : node.children.reduce((sum, c) => sum + lists(c), 0));
export const keyOf = (node: Pick<Node, 'kind' | 'id'>) => `${node.kind}:${node.id}`;
export const locationOf = ({ workspace, kind, id, name }: Node): ClickupLocation => ({
  workspace,
  kind,
  id,
  name,
});

/** `nodes` holding a name with `words`, each with the path down to it; every node when none. */
export function matching(nodes: Node[], words: string): Node[] {
  if (!words) return nodes;
  return nodes.flatMap((node) => {
    if (node.name.toLowerCase().includes(words)) return [node];
    const children = matching(node.children, words);
    return children.length ? [{ ...node, children, lists: lists(node) }] : [];
  });
}

/** The first List in `nodes`, and the Space and Folder above it, which the tree opens on. */
function firstList(nodes: Node[], above: Node[] = []): Node[] | undefined {
  for (const node of nodes) {
    if (node.kind === 'list') return [...above, node];
    const found = firstList(node.children, [...above, node]);
    if (found) return found;
  }
  return undefined;
}

export const firstPath = (trees: ReturnType<typeof nodesOf>) =>
  firstList(trees.flatMap((t) => t.nodes)) ?? [];

/** The List the Follow dialog starts on: the first one of the workspaces. */
export function firstLocation(
  workspaces: readonly ClickupWorkspace[],
): ClickupLocation | undefined {
  const first = firstPath(nodesOf(workspaces)).at(-1);
  return first && locationOf(first);
}
