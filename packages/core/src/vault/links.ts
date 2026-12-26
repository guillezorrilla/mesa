// A note's links (CONTEXT.md, Vault reader): the wikilinks, embeds, and relative Markdown links its
// body writes, and the vault item each one leads to, found the way Obsidian finds it. The one owner
// for links, so the reader, backlinks, and the project context agree. Pure: no file is read here.

/** One link as a note's body writes it. */
export type NoteLink = {
  /** As written: `[[tide#Tables|tides]]`, `![[chart.png]]`, `[chart](../raw/chart.png)`. */
  text: string;
  /** Where `text` starts and ends in the body, as string offsets. */
  start: number;
  end: number;
  syntax: 'wikilink' | 'markdown';
  /** `![[...]]` or `![...](...)`: shown in place instead of linked. */
  embed: boolean;
  /**
   * What it names, decoded, without its subpath: a path, a path's end, or a file name. Empty
   * for the note itself.
   */
  target: string;
  /** A heading (`Tables`, `Tables#Neap`) or block (`^a1b2`) after the first `#`. */
  subpath?: string;
  /** The words it shows: a wikilink's after `|`, a Markdown link's in brackets. */
  alias?: string;
};

/** Where a link leads: one item, none (`broken`), or more than one (`ambiguous`, never guessed). */
export type LinkResolution =
  | { status: 'resolved'; path: string }
  | { status: 'broken' }
  | { status: 'ambiguous'; candidates: string[] };

export type VaultLink = NoteLink & LinkResolution;
