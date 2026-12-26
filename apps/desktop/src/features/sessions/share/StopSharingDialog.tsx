import { ActionDialog } from '@/components/layout/ActionDialog';

/** Asks before a share's link stops working. */
export function StopSharingDialog(props: { onStop: () => void; onCancel: () => void }) {
  return (
    <ActionDialog
      testId="stop-sharing"
      title="Stop sharing this session?"
      description="The link stops working for everyone who has it. Share again to make a new one."
      submit={{
        label: 'Stop sharing',
        testId: 'stop-sharing-sure',
        disabled: false,
        variant: 'destructive',
      }}
      onSubmit={() => {
        props.onCancel();
        props.onStop();
      }}
      onCancel={props.onCancel}
    />
  );
}
