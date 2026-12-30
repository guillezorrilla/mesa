import { ActionDialog } from '@/components/layout/ActionDialog';

/** Asks before leaving a view or workspace that has unsaved edits. */
export function UnsavedFilesDialog(props: { onDiscard: () => void; onCancel: () => void }) {
  return (
    <ActionDialog
      testId="file-navigation-dialog"
      title="Discard unsaved changes?"
      description="Cancel to go back and save your work."
      submit={{
        label: 'Discard changes',
        testId: 'confirm-file-navigation',
        disabled: false,
        variant: 'destructive',
      }}
      onSubmit={props.onDiscard}
      onCancel={props.onCancel}
    >
      <p className="text-sm">Unsaved edits will be lost.</p>
    </ActionDialog>
  );
}
