/** A fenced code block, to the line that holds only its fence, or to the end; not code on one line. */
const FENCED =
  /^[ \t]*(`{3,}(?![^\n]*`)|~{3,})[^\n]*(?:\n(?![ \t]*\1[`~]*[ \t]*$)[^\n]*)*(?:\n[^\n]*)?/gm;

/** The bots `text` mentions as `@name`, each once; not those in a code block. Pure, for the desktop and the phone. */
export function mentioned<T extends { name: string }>(text: string, bots: readonly T[]): T[] {
  const names = new Set(
    [...text.replace(FENCED, '').matchAll(/(?:^|[\s(,])@([a-z0-9-]+)(?![\w/.]*[\w/])/gi)].map((m) =>
      m[1]?.toLowerCase(),
    ),
  );
  return bots.filter(({ name }) => names.has(name));
}
