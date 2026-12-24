import { ActionDialog } from '@/components/layout/ActionDialog';

/** Confirms moving a file, or a folder with all in it, to the Trash. */
export function DeleteFileDialog(props: {
  path: string;
  folder?: boolean;
  busy: boolean;
  onDelete: () => void;
  onCancel: () => void;
}) {
  const all = props.folder ? ' and everything in it' : '';
  return (
    <ActionDialog
      testId="file-delete-dialog"
      title={props.folder ? 'Delete folder?' : 'Delete file?'}
      description={`Move ${props.path}${all} to the Trash. You can put it back from there.`}
      submit={{
        label: 'Delete',
        testId: 'confirm-file-delete',
        disabled: props.busy,
        variant: 'destructive',
      }}
      onCancel={props.onCancel}
      onSubmit={props.onDelete}
    >
      <p className="font-mono text-sm">{props.path}</p>
    </ActionDialog>
  );
}
