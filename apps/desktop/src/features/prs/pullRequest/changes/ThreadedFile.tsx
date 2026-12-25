import { NoteCount } from '@/features/git/diff/fileList/NoteCount';
import type { LineSlots } from '@/features/git/diff/GitDiffRows';
import { isAt, type LineNumbers } from '@/features/git/diff/lines/lineRef';
import { type LineSpan, useLinePick } from '@/features/git/diff/notes/useLinePick';
import { DiffFileSection, type StackedFile } from '@/features/git/diff/stack/DiffFileSection';
import type { OnLine } from '../threads/onLine';
import { sits } from '../threads/threadPlace';
import type { PrWriting } from '../writing/usePrWriting';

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
}) {
  const { notes, writing } = props;
  const { file } = props.section;
  const gutter = useLinePick({
    name: plusName,
    title: 'Comment (C). Shift and another plus, or a drag, for several lines',
    old: true,
    marked: writing.comments.filter(({ path }) => path === file.path),
    onPick: (span) => writing.comment(file.path, span),
    onExtend: (side, line) => writing.extend(file.path, side, line),
  });
  const loose = notes.filter(({ place }) => !sits(place, file.rows));
  const placed = notes.filter((note) => !loose.includes(note));
  const at = (line: LineNumbers) => placed.filter(({ place }) => isAt(line, place));
  const slots: LineSlots = {
    held: (line) => at(line).length > 0,
    gutter,
    below: (line) => {
      const here = at(line);
      return here.length ? (
        <div className="px-3">{here.map((note) => note.draw(false))}</div>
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
