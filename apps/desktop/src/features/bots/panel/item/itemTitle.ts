/** Past this many characters a title is a headline and what follows it. */
const LONG = 80;

/** A long title as its first clause and the rest, where it has one; a short one is whole. */
export function titleParts(title: string): { headline: string; rest?: string } {
  const [, headline, rest] = /^(.{12,80}?)(?:: |\. )(.+)$/s.exec(title) ?? [];
  return title.length > LONG && headline && rest ? { headline, rest } : { headline: title };
}
