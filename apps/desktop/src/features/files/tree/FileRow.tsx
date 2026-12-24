import { Folder, FolderOpen } from 'lucide-react';
import type { KeyboardEvent, MouseEvent, Ref } from 'react';
import { TreeFolderRow } from '@/components/lists/TreeFolderRow';
import { cn } from '@/lib/utils';
import { fileIcon } from './fileIcon';
import { isStaged, statusLook, statusWords } from './fileStatus';
import { parentOf, type TreeRow } from './treeRows';

const ROW =
  'flex w-full items-center gap-1.5 rounded-md py-1 pr-3 text-left hover:bg-accent/60 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring aria-selected:bg-state-working/15';
const INDENT = 14;
export const rowIndent = (depth: number) => depth * INDENT + 8;
/** Past the chevron a folder has: 16 px and its gap. */
export const nameIndent = (depth: number) => rowIndent(depth) + 22;

/**
 * A row of the tree: a folder, with a dot while it holds a change, or a file toned by its git
 * status, with the status's letter at its right, in a chip once all of the change is staged.
 */
export function FileRow(props: {
  ref?: Ref<HTMLButtonElement>;
  row: TreeRow;
  selected: boolean;
  /** The one row Tab stops at. */
  tabStop: boolean;
  onOpen: () => void;
  onFocus: () => void;
  onKeyDown: (event: KeyboardEvent<HTMLButtonElement>) => void;
}) {
  const { entry, path, name, depth, open } = props.row;
  const look = statusLook(entry);
  const words = statusWords(entry);
  const folder = entry.kind === 'directory';
  const button = {
    ref: props.ref,
    role: 'treeitem',
    'aria-level': depth + 1,
    'aria-selected': props.selected,
    'data-file-row': path,
    // Where a file dropped on this row goes.
    'data-folder': folder ? path : parentOf(path),
    tabIndex: props.tabStop ? 0 : -1,
    title: words ? `${path} (${words})` : path,
    onClick: (event: MouseEvent<HTMLButtonElement>) => {
      // WebKit leaves a clicked button without the focus, and the row's keys need it.
      event.currentTarget.focus();
      props.onOpen();
    },
    onFocus: props.onFocus,
    onKeyDown: props.onKeyDown,
  };
  if (folder)
    return (
      <TreeFolderRow
        name={name}
        expanded={open}
        indent={rowIndent(depth)}
        icon={{ open: FolderOpen, closed: Folder }}
        trailing={
          entry.changed && (
            <span
              role="img"
              aria-label="Holds changes"
              className="block size-1.5 rounded-full bg-state-waiting"
            />
          )
        }
        className={cn(ROW, look?.tone)}
        {...button}
      />
    );
  const [Icon, tone] = fileIcon(path);
  return (
    <button
      type="button"
      className={cn(ROW, look?.tone)}
      style={{ paddingLeft: nameIndent(depth) }}
      {...button}
    >
      <Icon aria-hidden className={cn('size-3.5 shrink-0', tone)} />
      <span className={cn('truncate', entry.status === 'deleted' && 'line-through')}>{name}</span>
      {look?.letter && (
        <span
          role="img"
          aria-label={words}
          className={cn(
            'ml-auto shrink-0 rounded px-1 font-mono text-xs font-medium',
            isStaged(entry) && 'bg-current/15',
          )}
        >
          {look.letter}
        </span>
      )}
    </button>
  );
}
