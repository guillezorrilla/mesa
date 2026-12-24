/** A link in a terminal line: what it opens, and the 0-based column it starts at. */
export type TerminalLink = { kind: 'web' | 'file'; target: string; at: number };

/** What may stand before a path, and after it. */
const BEFORE = /(?:^|[\s('"`[])/.source;
const AFTER = /(?=$|[\s)\]}'"`>,;:]|\.+(?:\s|$))/.source;
/** Folders and a name, or a name alone that has an extension; then a line and a column, or not. */
const PATH = /((?:(?:\/?[\w.@+-]+\/)+[\w.@+-]*[\w@+-]|[\w.@+-]+\.[\w+-]+)(?::\d+(?::\d+)?)?)/
  .source;
const FILE = new RegExp(BEFORE + PATH + AFTER, 'g');

/**
 * The links in one line of a terminal: web addresses, without the punctuation after them, and what
 * reads as a file's path (`src/app.ts`, `src/app.ts:12:3`) and is not part of one. Whether there is
 * such a file is the caller's to check.
 */
export function terminalLinks(line: string): TerminalLink[] {
  const web = [...line.matchAll(/https?:\/\/[^\s<>"'`]+/g)].map((match) => ({
    kind: 'web' as const,
    target: match[0].replace(/[),.;!?\]}]+$/, ''),
    at: match.index,
  }));
  const files = [...line.matchAll(FILE)].map((match) => {
    const target = match[1] as string;
    return { kind: 'file' as const, target, at: match.index + match[0].indexOf(target) };
  });
  const inWeb = (at: number) =>
    web.some((link) => at >= link.at && at < link.at + link.target.length);
  return [...web, ...files.filter((file) => !inWeb(file.at))];
}
