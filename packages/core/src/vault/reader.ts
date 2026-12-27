import type { CanvasData } from './canvas.js';
import type { Frontmatter } from './frontmatter.js';
import type { VaultItem } from './item.js';
import type { VaultLink } from './links.js';
import type { SourcePassage } from './tidy.js';

// What the reader shows of one vault item (CONTEXT.md, Vault reader): `mesa vault read`.

/** What Mesa can show of an item, by its kind; `unsupported` says why it shows none. */
export type VaultPreview =
  | { preview: 'markdown'; frontmatter: Frontmatter; body: string; links: VaultLink[] }
  | { preview: 'canvas'; nodes: number; edges: number; texts: string[]; canvas: CanvasData | null }
  | { preview: 'base'; yaml: string; views?: string[] }
  | { preview: 'image'; type: string; bytes: string }
  | { preview: 'unsupported'; reason: string };

export type VaultRead = VaultItem & {
  /** `obsidian://open` for this exact item. */
  uri: string;
  /** Every other Markdown item with a link that resolves to this one, by path. */
  backlinks: string[];
  captureVersion?: string;
  fingerprint?: string;
  passages?: string[];
  evidence?: { canCite: boolean; version: string; sources: (SourcePassage | null)[] };
} & VaultPreview;
