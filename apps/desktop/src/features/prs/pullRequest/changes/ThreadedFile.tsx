import type { ReactNode } from 'react';
import { NoteCount } from '@/features/git/diff/fileList/NoteCount';
import type { LineSlots } from '@/features/git/diff/GitDiffRows';
import { isAt, type LineNumbers } from '@/features/git/diff/lines/lineRef';
import { DiffFileSection, type StackedFile } from '@/features/git/diff/stack/DiffFileSection';
import { sits, type Thread } from '../threads/threadPlace';

/** A file's diff with its threads: each under its line, and above the lines those on none. */
export function ThreadedFile(props: {
  section: StackedFile;
  /** The file's threads. */
  threads: readonly Thread[];
  /** Draws one; `placed`: on no line, so it says its own place. */
  renderThread: (thread: Thread, placed: boolean) => ReactNode;
}) {
  const { threads, renderThread } = props;
  const { file } = props.section;
  const loose = threads.filter((thread) => !sits(thread, file.rows));
  const at = (line: LineNumbers) =>
    threads.filter((thread) => !loose.includes(thread) && isAt(line, thread));
  const slots: LineSlots = {
    held: (line) => at(line).length > 0,
    below: (line) => {
      const here = at(line);
      return here.length ? (
        <div className="px-3">{here.map((thread) => renderThread(thread, false))}</div>
      ) : null;
    },
  };
  return (
    <DiffFileSection
      {...props.section}
      rows={file.rows}
      slots={slots}
      before={loose.length ? loose.map((thread) => renderThread(thread, true)) : undefined}
      actions={
        threads.length ? (
          <span className="mx-1.5 flex">
            <NoteCount count={threads.length} />
          </span>
        ) : undefined
      }
    />
  );
}
