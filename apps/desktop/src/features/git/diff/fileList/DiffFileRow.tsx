import { cn } from '@/lib/utils';
import type { DiffFile } from '../diffFiles';
import { ChangedFileFace } from './ChangedFileFace';
import { treeRow } from './treeKeys';

const STATUS_NAME = {
  A: 'Added',
  M: 'Modified',
  D: 'Deleted',
  R: 'Renamed',
  '?': 'New',
  U: 'In conflict',
} as const;

/** One changed file's row, `indent` px in, or flat with its folder; a click shows its diff. */
export function DiffFileRow(props: {
  file: DiffFile;
  current: boolean;
  indent?: number;
  notes?: number;
  isNew?: boolean;
  onShow: (key: string) => void;
}) {
  const { file, current } = props;
  return (
    <button
      type="button"
      aria-current={current || undefined}
      title={`${STATUS_NAME[file.status]}: ${file.path}`}
      style={{ paddingLeft: props.indent }}
      className={cn(
        'flex w-full items-center gap-2 px-3 py-1 text-left text-sm hover:bg-accent/50',
        current && 'bg-accent hover:bg-accent',
      )}
      onClick={() => props.onShow(file.key)}
      {...treeRow(file.key)}
    >
      <ChangedFileFace
        file={file}
        withFolder={props.indent === undefined}
        notes={props.notes}
        isNew={props.isNew}
      />
    </button>
  );
}
