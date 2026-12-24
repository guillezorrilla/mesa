import { ActionDialog } from '@/components/layout/ActionDialog';

/** Asks before a message an agent wrote takes the place of the one typed. */
export function ReplaceMessageDialog(props: { onReplace: () => void; onCancel: () => void }) {
  return (
    <ActionDialog
      testId="replace-commit-message"
      title="Replace your commit message?"
      description="The agent wrote a new message. Replacing loses the one you typed."
      submit={{ label: 'Replace', testId: 'replace-commit-message-submit', disabled: false }}
      onSubmit={props.onReplace}
      onCancel={props.onCancel}
    />
  );
}
