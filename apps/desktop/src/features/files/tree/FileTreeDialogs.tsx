import { GitDiscardDialog } from '@/features/git/changes/GitDiscardDialog';
import { CreateFileDialog } from '../dialogs/CreateFileDialog';
import { DeleteFileDialog } from '../dialogs/DeleteFileDialog';
import type { TreeCommands } from './useTreeCommands';

/** The dialog the tree asks with, if any: a new file or folder, a delete, or a discard. */
export function FileTreeDialogs(props: {
  project: string;
  checkout: string;
  busy: boolean;
  dialog: TreeCommands['dialog'];
}) {
  const { asking, cancel, create, remove, discarded } = props.dialog;
  if (asking?.kind === 'create')
    return (
      <CreateFileDialog
        folder={asking.folder}
        inside={asking.inside}
        busy={props.busy}
        onCreate={(path) => create(path, asking.folder)}
        onCancel={cancel}
      />
    );
  if (asking?.kind === 'delete')
    return (
      <DeleteFileDialog
        path={asking.row.path}
        folder={asking.row.entry.kind === 'directory'}
        busy={props.busy}
        onDelete={() => remove(asking.row.path)}
        onCancel={cancel}
      />
    );
  if (asking?.kind === 'discard')
    return (
      <GitDiscardDialog
        project={props.project}
        checkout={props.checkout || undefined}
        request={{ changes: [asking.change], all: false }}
        onDone={() => discarded(asking.change)}
        onCancel={cancel}
      />
    );
  return null;
}
