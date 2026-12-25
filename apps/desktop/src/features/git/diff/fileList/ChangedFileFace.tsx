import { Stat } from '@/components/figures/Stat';
import { fileIcon } from '@/features/files/tree/fileIcon';
import { nameOf, parentOf } from '@/lib/text/path';
import { cn } from '@/lib/utils';
import type { DiffFile } from '../diffFiles';
import { NewMark } from './NewMark';
import { NoteCount } from './NoteCount';

const STATUS_TONE: Record<DiffFile['status'], string> = {
  M: 'text-state-waiting',
  A: 'text-state-idle',
  D: 'text-state-failed',
  R: 'text-state-working',
  '?': 'text-state-idle',
  U: 'text-state-failed',
};

/** What a changed file's row says: its icon, its name in its status's colour, whether it is new to the person, its notes and lines, and its letter. */
export function ChangedFileFace(props: {
  file: Pick<DiffFile, 'path' | 'status' | 'added' | 'removed'>;
  /** Its folder after its name, where nothing else says which it is in. */
  withFolder?: boolean;
  notes?: number;
  isNew?: boolean;
}) {
  const { file } = props;
  const [Icon, iconTone] = fileIcon(file.path);
  const tone = STATUS_TONE[file.status];
  const folder = props.withFolder && parentOf(file.path);
  return (
    <>
      <Icon aria-hidden className={cn('size-4 shrink-0', iconTone)} />
      <span className={cn('truncate', tone, file.status === 'D' && 'line-through')}>
        {nameOf(file.path)}
      </span>
      {folder && (
        <span className="min-w-0 shrink-[4] truncate text-xs text-muted-foreground">{folder}</span>
      )}
      <span className="ml-auto flex shrink-0 items-center gap-2 pl-1">
        {props.isNew && <NewMark />}
        {props.notes ? <NoteCount count={props.notes} /> : null}
        {file.added + file.removed > 0 && (
          <span className="@max-[14rem]:hidden">
            <Stat added={file.added} removed={file.removed} />
          </span>
        )}
        <span className={cn('w-[1ch] text-center font-mono text-xs font-semibold', tone)}>
          {file.status === '?' ? 'U' : file.status === 'U' ? '!' : file.status}
        </span>
      </span>
    </>
  );
}
