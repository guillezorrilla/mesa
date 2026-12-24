import type { CSSProperties } from 'react';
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

/** One changed file's row, `indent` px in; a click shows its diff. */
export function DiffFileRow(props: {
  file: DiffFile;
  current: boolean;
  withFolder?: boolean;
  indent?: number;
  notes?: number;
  onShow: (key: string) => void;
}) {
  const { file, current } = props;
  const style: CSSProperties | undefined =
    props.indent === undefined ? undefined : { paddingLeft: props.indent };
  return (
    <button
      type="button"
      aria-current={current || undefined}
      title={`${STATUS_NAME[file.status]}: ${file.path}`}
      style={style}
      className={cn(
        'flex w-full items-center gap-2 px-3 py-1 text-left text-sm hover:bg-accent/50',
        current && 'bg-accent hover:bg-accent',
      )}
      onClick={() => props.onShow(file.key)}
      {...treeRow(file.key)}
    >
      <ChangedFileFace file={file} withFolder={props.withFolder} notes={props.notes} />
    </button>
  );
}
