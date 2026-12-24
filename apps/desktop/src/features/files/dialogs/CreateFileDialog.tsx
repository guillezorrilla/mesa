import { ActionDialog } from '@/components/layout/ActionDialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';

/** Asks for the path of a new file or folder, in the folder `inside` of the checkout. */
export function CreateFileDialog(props: {
  folder: boolean;
  /** `''` is the checkout's top folder. */
  inside: string;
  busy: boolean;
  onCreate: (path: string) => void;
  onCancel: () => void;
}) {
  const { folder, inside } = props;
  const what = folder ? 'folder' : 'file';
  return (
    <ActionDialog
      testId="file-create-dialog"
      title={`Create ${what}`}
      description={`Create one ${what} in ${inside || 'an existing folder of this checkout'}.`}
      submit={{ label: 'Create', testId: 'confirm-file-create', disabled: props.busy }}
      onCancel={props.onCancel}
      onSubmit={(form) => {
        const path = String(new FormData(form).get('path') ?? '');
        props.onCreate(inside ? `${inside}/${path}` : path);
      }}
    >
      <Label htmlFor="new-file-path">{inside ? 'Name' : 'Repository-relative path'}</Label>
      <Input
        id="new-file-path"
        name="path"
        required
        placeholder={folder ? 'notes' : inside ? 'notes.md' : 'docs/notes.md'}
      />
    </ActionDialog>
  );
}
