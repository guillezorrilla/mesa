import { ActionDialog } from '@/components/ActionDialog';

/** Asks before a worker's Stop, from its Crew card or its card in the chat. */
export function StopWorkerDialog(props: {
  title: string;
  onStop: () => void;
  onCancel: () => void;
}) {
  return (
    <ActionDialog
      testId="crew-stop-dialog"
      title={`Stop ${props.title}?`}
      description="Its agent ends now. Its worktree, branch and reports stay."
      submit={{
        label: 'Stop',
        testId: 'crew-stop-confirm',
        disabled: false,
        variant: 'destructive',
      }}
      onSubmit={props.onStop}
      onCancel={props.onCancel}
    />
  );
}
