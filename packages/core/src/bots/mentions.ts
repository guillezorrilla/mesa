/** The bots `text` mentions as `@name`, each once. Pure, for the desktop and the phone. */
export function mentioned<T extends { name: string }>(text: string, bots: readonly T[]): T[] {
  const names = new Set(
    [...text.matchAll(/(?:^|[\s(,])@([a-z0-9-]+)(?![\w/.]*[\w/])/gi)].map((m) =>
      m[1]?.toLowerCase(),
    ),
  );
  return bots.filter(({ name }) => names.has(name));
}
