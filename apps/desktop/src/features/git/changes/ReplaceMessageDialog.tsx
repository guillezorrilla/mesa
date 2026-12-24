import { ActionDialog } from '@/components/layout/ActionDialog';

/** Asks before what an agent writes takes the place of the `words` typed. */
export function ReplaceMessageDialog(props: {
  words: string;
  onReplace: () => void;
  onCancel: () => void;
}) {
  return (
    <ActionDialog
      testId="replace-commit-message"
      title={`Replace your ${props.words}?`}
      description="The agent writes it new. Replacing loses what you typed."
      submit={{ label: 'Replace', testId: 'replace-commit-message-submit', disabled: false }}
      onSubmit={props.onReplace}
      onCancel={props.onCancel}
    />
  );
}
