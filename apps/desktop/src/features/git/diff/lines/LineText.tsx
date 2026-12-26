import type { Span } from './changedWords';
import type { Ink } from './diffColours';

const SPACES =
  'bg-[radial-gradient(circle,var(--muted-foreground)_0.75px,transparent_1px)] bg-size-[1ch_100%]';
const TABS =
  'bg-[linear-gradient(var(--muted-foreground),var(--muted-foreground))] bg-size-[calc(100%-4px)_1px] bg-center bg-no-repeat';

/** A colour as a line draws it: `--ink`, set by a changed line, is how much of it stays on the tint. */
const inkOn = (color: string) =>
  `color-mix(in oklab, ${color} var(--ink, 100%), var(--foreground))`;

/** Where a line's drawing changes: a colour starts, a marked word starts or ends. */
function cuts(text: string, inks: readonly Ink[], marks: readonly Span[]) {
  const at = new Set([0, text.length]);
  for (const { from } of inks) if (from < text.length) at.add(from);
  for (const [from, to] of marks) at.add(from).add(to);
  return [...at].sort((a, b) => a - b);
}

/** A line's text in its colours, its changed words marked, its spaces and tabs drawn when asked. */
export function LineText(props: {
  text: string;
  inks?: readonly Ink[];
  marks?: readonly Span[];
  /** The changed words' background. */
  markClass: string;
  whitespace: boolean;
}) {
  const { text, inks = [], marks = [], whitespace } = props;
  if (!inks.length && !marks.length && !whitespace) return text;
  const at = cuts(text, inks, marks);
  let ink = 0;
  return at.slice(0, -1).map((from, i) => {
    const to = at[i + 1] ?? text.length;
    while ((inks[ink + 1]?.from ?? Number.POSITIVE_INFINITY) <= from) ink++;
    const { color, italic } = inks[ink] ?? {};
    const marked = marks.some(([start, end]) => start <= from && to <= end);
    const part = text.slice(from, to);
    return (
      <span
        key={from}
        className={marked ? props.markClass : undefined}
        style={color ? { color: inkOn(color), ...(italic && { fontStyle: 'italic' }) } : undefined}
      >
        {whitespace ? <Spaces text={part} /> : part}
      </span>
    );
  });
}

/** The same characters, with a dot behind each space and a line behind each tab. */
function Spaces({ text }: { text: string }) {
  return text.split(/( +|\t+)/).map((part, i) =>
    /^[ \t]/.test(part) ? (
      // biome-ignore lint/suspicious/noArrayIndexKey: the parts of one line of text, with no state.
      <span key={i} className={part[0] === '\t' ? TABS : SPACES}>
        {part}
      </span>
    ) : (
      part
    ),
  );
}
