import { useState } from 'react';
import { NoteCount } from '@/features/git/diff/fileList/NoteCount';
import type { LineSlots } from '@/features/git/diff/GitDiffRows';
import { isAt, type LineNumbers } from '@/features/git/diff/lines/lineRef';
import { type LineSpan, useLinePick } from '@/features/git/diff/notes/useLinePick';
import { DiffFileSection, type StackedFile } from '@/features/git/diff/stack/DiffFileSection';
import type { OnLine } from '../threads/onLine';
import { sits } from '../threads/threadPlace';
import type { PrWriting } from '../writing/usePrWriting';
import { OldLineAsk, OldLineNote } from './OldLine';

const plusName = (line: number, side: LineSpan['side']) =>
  `Comment on line ${line}${side === 'old' ? ' (old)' : ''}`;

/**
 * A file's diff with what is said and written on it: each under its line, and above the lines those
 * on none; with a + on every line to write there.
 */
export function ThreadedFile(props: {
  section: StackedFile;
  notes: readonly OnLine[];
  writing: PrWriting;
  /**
   * Shows all the changes; given when these are only those since my review. Their old lines are of
   * the commit I reviewed, not of the base, so a comment on one would land elsewhere.
   */
  onAll?: () => void;
}) {
  const { notes, writing, onAll } = props;
  const { file } = props.section;
  // The old line that said it needs all the changes.
  const [asked, ask] = useState<number>();
  const pick = useLinePick({
    name: plusName,
    title: 'Comment (C). Shift and another plus, or a drag, for several lines',
    old: !onAll,
    marked: writing.comments.filter(
      ({ path, side }) => path === file.path && !(onAll && side === 'old'),
    ),
    onPick: (span) => writing.comment(file.path, span),
    onExtend: (side, line) => writing.extend(file.path, side, line),
  });
  const loose = notes.filter(({ place }) => !sits(place, file.rows));
  const placed = notes.filter((note) => !loose.includes(note));
  const isAsked = ({ oldLine }: LineNumbers) => oldLine !== undefined && oldLine === asked;
  const at = (line: LineNumbers) => placed.filter(({ place }) => isAt(line, place));
  const slots: LineSlots = {
    held: (line) => at(line).length > 0 || (onAll !== undefined && isAsked(line)),
    gutter: (line, side) =>
      onAll && side === 'old' ? (
        <OldLineAsk
          line={line.oldLine}
          asked={isAsked(line)}
          onAsk={() => ask(isAsked(line) ? undefined : line.oldLine)}
        />
      ) : (
        pick(line, side)
      ),
    below: (line) => {
      const here = at(line);
      const says = onAll && isAsked(line);
      return here.length || says ? (
        <div className="px-3">
          {says && <OldLineNote onAll={onAll} />}
          {here.map((note) => note.draw(false))}
        </div>
      ) : null;
    },
  };
  const count = notes.filter(({ counts }) => counts).length;
  return (
    <DiffFileSection
      {...props.section}
      rows={file.rows}
      slots={slots}
      before={loose.length ? loose.map((note) => note.draw(true)) : undefined}
      actions={
        count > 0 ? (
          <span className="mx-1.5 flex">
            <NoteCount count={count} />
          </span>
        ) : undefined
      }
    />
  );
}
