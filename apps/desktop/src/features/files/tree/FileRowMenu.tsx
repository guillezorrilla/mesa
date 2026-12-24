import {
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuShortcut,
} from '@/components/ui/context-menu';
import { usePlace } from '@/lib/place/usePlace';
import { isStaged } from './fileStatus';
import type { TreeRow } from './treeRows';

export type RowAction =
  | 'new-file'
  | 'new-folder'
  | 'stage'
  | 'unstage'
  | 'discard'
  | 'rename'
  | 'delete'
  | 'copy'
  | 'copy-path'
  | 'copy-relative'
  | 'reveal'
  | 'find';

/** What can be done with the row right-clicked; with none, the empty space under the rows. */
export function FileRowMenu(props: {
  row?: TreeRow;
  /** It is, or holds, the open file with changes not saved: moving it would lose them. */
  unsaved: boolean;
  busy: boolean;
  onAction: (action: RowAction) => void;
  /** Once it has closed, for the focus to go somewhere. */
  onClosed: () => void;
}) {
  const { machine } = usePlace();
  const entry = props.row?.entry;
  const gone = entry?.status === 'deleted';
  // Finder and the clipboard are this Mac's, and a machine's files are not on it.
  const away = gone || machine !== undefined;
  const item = (action: RowAction, label: string, disabled = false, shortcut?: string) => (
    <ContextMenuItem
      disabled={disabled || props.busy}
      variant={action === 'delete' || action === 'discard' ? 'destructive' : 'default'}
      onSelect={() => props.onAction(action)}
    >
      {label}
      {shortcut && <ContextMenuShortcut>{shortcut}</ContextMenuShortcut>}
    </ContextMenuItem>
  );
  return (
    <ContextMenuContent
      className="min-w-52"
      onCloseAutoFocus={(event) => {
        event.preventDefault();
        props.onClosed();
      }}
    >
      {item('new-file', 'New file...')}
      {item('new-folder', 'New folder...')}
      {entry && (
        <>
          <ContextMenuSeparator />
          {entry.change && (
            <>
              {isStaged(entry) ? item('unstage', 'Unstage') : item('stage', 'Stage')}
              {item('discard', 'Discard changes...', props.unsaved || entry.change.conflicted)}
              <ContextMenuSeparator />
            </>
          )}
          {item('rename', 'Rename', gone || props.unsaved, 'F2')}
          {item('delete', 'Delete...', gone || props.unsaved, '⌘⌫')}
          <ContextMenuSeparator />
          {item('copy', 'Copy', away)}
          {item('copy-path', 'Copy path')}
          {item('copy-relative', 'Copy relative path')}
          <ContextMenuSeparator />
          {item('reveal', 'Reveal in Finder', away)}
          {entry.kind === 'directory' && item('find', 'Find in folder...', gone)}
        </>
      )}
    </ContextMenuContent>
  );
}
