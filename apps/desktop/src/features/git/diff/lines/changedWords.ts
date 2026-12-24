/** A stretch of a line, from its first character to past its last. */
export type Span = readonly [from: number, to: number];

/** Past this many words to compare with as many, a line is a rewrite and gets no marks. */
const MOST = 60_000;
/** Lines that share less than this much of the longer one read better whole. */
const ALIKE = 0.4;

const wordsOf = (text: string) => text.match(/[\p{L}\p{N}_]+|\s+|[^\p{L}\p{N}_\s]/gu) ?? [];

/** Which words of `a` and `b` are in their longest common run of words, in order. */
function shared(a: string[], b: string[]) {
  const wide = b.length + 1;
  const best = new Uint32Array((a.length + 1) * wide);
  for (let i = a.length - 1; i >= 0; i--)
    for (let j = b.length - 1; j >= 0; j--)
      best[i * wide + j] =
        a[i] === b[j]
          ? 1 + (best[(i + 1) * wide + j + 1] ?? 0)
          : Math.max(best[(i + 1) * wide + j] ?? 0, best[i * wide + j + 1] ?? 0);
  const [inA, inB] = [new Set<number>(), new Set<number>()];
  for (let i = 0, j = 0; i < a.length && j < b.length; ) {
    if (a[i] === b[j]) {
      inA.add(i++);
      inB.add(j++);
    } else if ((best[(i + 1) * wide + j] ?? 0) >= (best[i * wide + j + 1] ?? 0)) i++;
    else j++;
  }
  return [inA, inB] as const;
}

/** The words not `kept`, neighbours joined, a space between two of them too. */
function spans(words: string[], kept: ReadonlySet<number>): Span[] {
  const out: [number, number][] = [];
  let at = 0;
  words.forEach((word, i) => {
    const bridge = !word.trim() && !kept.has(i - 1) && !kept.has(i + 1) && i > 0;
    if (!kept.has(i) || (bridge && i < words.length - 1)) {
      const last = out.at(-1);
      if (last?.[1] === at) last[1] = at + word.length;
      else out.push([at, at + word.length]);
    }
    at += word.length;
  });
  return out;
}

/**
 * What changed inside a line that was `left` and is `right`, by whole words, on each side; none
 * when the two have too little in common for a mark to say anything.
 */
export function changedWords(left: string, right: string): { left: Span[]; right: Span[] } {
  const none = { left: [], right: [] };
  if (left === right) return none;
  const [a, b] = [wordsOf(left), wordsOf(right)];
  if (a.length * b.length > MOST) return none;
  const [inA, inB] = shared(a, b);
  const alike = a.reduce((sum, word, i) => sum + (inA.has(i) ? word.trim().length : 0), 0);
  const longer = Math.max(left.trim().length, right.trim().length);
  // Only white space changed: that is all there is to mark.
  const same = left.replace(/\s/g, '') === right.replace(/\s/g, '');
  if (!same && alike < longer * ALIKE) return none;
  return { left: spans(a, inA), right: spans(b, inB) };
}
