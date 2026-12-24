/** A link in a terminal line: what it opens, and the 0-based column it starts at. */
export type TerminalLink = { kind: 'web' | 'file'; target: string; at: number };

/**
 * The links in one line of a terminal: web addresses, without the punctuation after them, and
 * files named with a line (`src/app.ts:12`) that are not part of one.
 */
export function terminalLinks(line: string): TerminalLink[] {
  const web = [...line.matchAll(/https?:\/\/[^\s<>"'`]+/g)].map((match) => ({
    kind: 'web' as const,
    target: match[0].replace(/[),.;!?\]}]+$/, ''),
    at: match.index,
  }));
  const files = [
    ...line.matchAll(
      /(?:^|[\s('"`])((?:\/?[\w.@+-]+\/)*[\w.@+-]+\.[\w+-]+:\d+(?::\d+)?)(?=$|[\s),;])/g,
    ),
  ].map((match) => {
    const target = match[1] as string;
    return { kind: 'file' as const, target, at: match.index + match[0].indexOf(target) };
  });
  const inWeb = (at: number) =>
    web.some((link) => at >= link.at && at < link.at + link.target.length);
  return [...web, ...files.filter((file) => !inWeb(file.at))];
}
