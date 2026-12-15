import type { Http } from '../lib/http.js';
import type { Site } from './connection.js';

// Browsing a Source as a tree (CONTEXT.md, Picker): a node's children, one page at a time, each
// an item to import or a container to open. Node ids and cursors are opaque strings the Source's
// tree makes and reads; the root is no node.

/** One child of a node. */
export type BrowseChild = {
  id: string;
  /** What it is, in the Source's words. */
  kind: string;
  title: string;
  /** An item's canonical import URL (links.ts resolves it), or a container's web URL. */
  url: string;
  /** False only when it surely has none; true may open on nothing. */
  hasChildren: boolean;
  /** Whether an import takes it (by its `url`); a container only holds items. */
  importable: boolean;
};

/** One page of a node's children: `cursor` asks for the next, absent at the end. */
export type BrowsePage = { children: BrowseChild[]; cursor?: string };

/** Which children: the page `cursor` names, and those under the node matching `search`. */
export type BrowseQuery = { cursor?: string; search?: string };

/**
 * A Source's tree (its row in SOURCES): `node`'s children, the root's when undefined, over the
 * Source's authorized fetch and the sites its connection reaches. Reads only.
 */
export type SourceTree = (
  get: Http,
  sites: Site[],
  node: string | undefined,
  query: BrowseQuery,
) => Promise<BrowsePage>;

/** How many children one page of a browse asks a Source for. */
export const BROWSE_PAGE_SIZE = 25;

/** How many descendants a walk ticks at most. */
export const DESCENDANTS_CAP = 200;

/** What a browse prints: the node (null for the root), its children, and what more there is. */
export type BrowseResult = BrowsePage & { node: string | null; capped?: boolean };
