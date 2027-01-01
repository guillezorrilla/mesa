/** Past this many characters a title is a headline and what follows it. */
const LONG = 80;

/** Whether `text` closes each bracket and quote it opens, so a break after it cuts no phrase. */
const whole = (text: string) => {
  const count = (mark: string) => text.split(mark).length - 1;
  return (
    count('(') === count(')') &&
    count('[') === count(']') &&
    count('"') % 2 === 0 &&
    count('`') % 2 === 0
  );
};

/**
 * A long title as its first clause and the rest, each in the title's own words; one that is short,
 * or has no sure break, is whole. A full stop breaks only after a word too long to be `St.` or
 * `vs.`, before a capital or a number.
 */
export function titleParts(title: string): { headline: string; rest?: string } {
  if (title.length <= LONG) return { headline: title };
  for (const { index } of title.matchAll(/: (?=\S)|(?<=\p{L}{4})\. (?=[\p{Lu}\d])/gu)) {
    const headline = title.slice(0, index + 1);
    if (headline.length > LONG) break;
    if (headline.length > 12 && whole(headline)) return { headline, rest: title.slice(index + 2) };
  }
  return { headline: title };
}
