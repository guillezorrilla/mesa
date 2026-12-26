import { cn } from '@/lib/utils';
import type { LineSlots } from '../GitDiffRows';
import { changedWords, type Span } from './changedWords';
import type { DiffColours, Ink } from './diffColours';
import type { Line } from './diffPieces';
import { LineText } from './LineText';

const HATCH =
  'bg-[repeating-linear-gradient(135deg,var(--color-border)_0,var(--color-border)_1px,transparent_1px,transparent_7px)]';
const NUMBER = 'select-none pr-3 text-right text-muted-foreground';
// On a tint the light theme's colours are drawn darker, so that every word keeps 4.5 to 1.
const INK = '[--ink:55%] dark:[--ink:100%]';
const REMOVED = {
  cell: `${INK} bg-state-failed/10`,
  word: 'rounded-xs bg-state-failed/20 dark:bg-state-failed/25',
  sign: 'text-[color-mix(in_oklab,var(--state-failed)_var(--ink),var(--foreground))]',
};
const ADDED = {
  cell: `${INK} bg-state-idle/10`,
  word: 'rounded-xs bg-state-idle/20 dark:bg-state-idle/25',
  sign: 'text-[color-mix(in_oklab,var(--state-idle)_var(--ink),var(--foreground))]',
};

/** How a line is drawn, the same for all of a diff's. */
export type LineLook = {
  side: boolean;
  wrap: boolean;
  numbers: boolean;
  whitespace: boolean;
  colours?: DiffColours;
};

/** One unchanged line, or one aligned removed/added pair, in the chosen layout, with its slots. */
export function DiffLine(props: {
  line: Line;
  change?: number;
  look: LineLook;
  slots?: LineSlots | undefined;
}) {
  const { line, slots, look } = props;
  const below = slots?.below(line);
  const Cells = look.side ? SideCells : InlineCells;
  return (
    // Contents, so its cells stay in the grid while a hover anywhere on the line shows the gutter.
    <div
      className="group/line contents"
      data-change={props.change}
      data-old={line.oldLine}
      data-new={line.newLine}
    >
      <Cells line={line} look={look} gutter={slots?.gutter} />
      {below && <div className="col-span-full">{below}</div>}
    </div>
  );
}

type CellsProps = { line: Line; look: LineLook; gutter: LineSlots['gutter'] };

function SideCells({ line, look, gutter }: CellsProps) {
  const changed = line.kind === 'change';
  const removed = changed && line.oldLine !== undefined;
  const added = changed && line.newLine !== undefined;
  const words = removed && added ? changedWords(line.left, line.right) : undefined;
  return (
    <>
      <span
        className={cn(
          NUMBER,
          'relative',
          removed && 'border-l-2 border-state-failed',
          removed && REMOVED.cell,
        )}
      >
        {look.numbers && line.oldLine}
        {removed && gutter?.(line, 'old')}
      </span>
      <Text
        look={look}
        text={line.left}
        inks={look.colours?.old.get(line.oldLine ?? 0)}
        marks={words?.left}
        markClass={REMOVED.word}
        className={cn('pl-2', removed && REMOVED.cell, changed && !removed && HATCH)}
      />
      <span
        className={cn(
          NUMBER,
          'relative border-l',
          added && 'border-l-2 border-state-idle',
          added && ADDED.cell,
        )}
      >
        {look.numbers && line.newLine}
        {gutter?.(line, 'new')}
      </span>
      <Text
        look={look}
        text={line.right}
        inks={look.colours?.new.get(line.newLine ?? 0)}
        marks={words?.right}
        markClass={ADDED.word}
        className={cn('pl-2', added && ADDED.cell, changed && !added && HATCH)}
      />
    </>
  );
}

/** Inline, a changed line is one side's alone (diffPieces); an unchanged one is both. */
function InlineCells({ line, look, gutter }: CellsProps) {
  const removed = line.kind === 'change' && line.oldLine !== undefined;
  const added = line.kind === 'change' && line.newLine !== undefined;
  const tone = removed ? REMOVED : added ? ADDED : undefined;
  const text = added ? line.right : line.left;
  const words =
    line.pair === undefined
      ? undefined
      : removed
        ? changedWords(text, line.pair).left
        : changedWords(line.pair, text).right;
  return (
    <>
      <span className={cn(NUMBER, tone?.cell)}>{look.numbers && line.oldLine}</span>
      <span className={cn(NUMBER, 'relative', tone?.cell)}>
        {look.numbers && line.newLine}
        {gutter?.(line, removed ? 'old' : 'new')}
      </span>
      <span className={cn('select-none', tone?.cell, tone?.sign)}>
        {removed ? '-' : added ? '+' : ' '}
      </span>
      <Text
        look={look}
        text={text}
        inks={
          removed
            ? look.colours?.old.get(line.oldLine ?? 0)
            : look.colours?.new.get(line.newLine ?? 0)
        }
        marks={words}
        markClass={tone?.word ?? ''}
        className={tone?.cell}
      />
    </>
  );
}

/** A line's text in its cell: wrapped, or cut at the cell's edge and moved by the diff's scrollbar. */
function Text(props: {
  look: LineLook;
  text: string;
  inks?: readonly Ink[] | undefined;
  marks?: readonly Span[] | undefined;
  markClass: string;
  className?: string | undefined;
}) {
  const { look } = props;
  const text = (
    <LineText
      text={props.text}
      inks={props.inks}
      marks={props.marks}
      markClass={props.markClass}
      whitespace={look.whitespace}
    />
  );
  if (look.wrap)
    return (
      <span className={cn('whitespace-pre-wrap [overflow-wrap:anywhere] pr-3', props.className)}>
        {text}
      </span>
    );
  return (
    <span className={cn('overflow-hidden whitespace-pre', props.className)}>
      <span className="inline-block [transform:translateX(calc(-1*var(--shift,0px)))]">{text}</span>
    </span>
  );
}
