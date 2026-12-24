import type { FileLink } from '@mesa/core';
import type { ILinkProvider, Terminal } from '@xterm/xterm';
import { type TerminalLink, terminalLinks } from './terminalLinks';

/** A link that leads somewhere: a web address, or a `file` that is there. */
export type FoundLink = TerminalLink & { file?: FileLink };

/** Of one line, at most this many paths are looked up. */
const MOST = 8;
/** How long, in ms, a path is known to be there, or not. */
const KNOWN_MS = 10_000;

/**
 * xterm's links for a session terminal: web addresses, and the paths that `find` knows a file for.
 * There are none while `taken`: a full-screen program has the mouse, and the clicks are its own.
 */
export function linkProvider(
  term: Terminal,
  deps: {
    find: (target: string) => Promise<FileLink | undefined>;
    taken: () => Promise<boolean>;
    onLink: (link: FoundLink, event: MouseEvent) => void;
  },
): ILinkProvider {
  const known = new Map<string, { at: number; file: Promise<FileLink | undefined> }>();
  const fileAt = (target: string) => {
    const last = known.get(target);
    if (last && Date.now() - last.at < KNOWN_MS) return last.file;
    if (last === undefined && known.size > 500) known.clear();
    const file = deps.find(target);
    known.set(target, { at: Date.now(), file });
    return file;
  };
  const linksIn = async (line: string): Promise<FoundLink[]> => {
    const printed = terminalLinks(line).slice(0, MOST);
    if (!printed.length || (await deps.taken())) return [];
    const found = await Promise.all(
      printed.map(async (link) =>
        link.kind === 'web' ? link : { ...link, file: await fileAt(link.target) },
      ),
    );
    return found.filter((link: FoundLink) => link.kind === 'web' || link.file);
  };
  return {
    provideLinks(lineNumber, callback) {
      const text = term.buffer.active.getLine(lineNumber - 1)?.translateToString(true) ?? '';
      linksIn(text).then(
        (links) =>
          callback(
            links.map((link) => ({
              text: link.target,
              range: {
                start: { x: link.at + 1, y: lineNumber },
                end: { x: link.at + link.target.length, y: lineNumber },
              },
              activate: (event: MouseEvent) => deps.onLink(link, event),
            })),
          ),
        () => callback(undefined),
      );
    },
  };
}
