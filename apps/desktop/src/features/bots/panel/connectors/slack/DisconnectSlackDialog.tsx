import { ActionDialog } from '@/components/layout/ActionDialog';

/** Asks before Slack goes: for every bot, its tokens and the list of who may ask with it. */
export function DisconnectSlackDialog(props: {
  team: string;
  acting: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  return (
    <ActionDialog
      testId="disconnect-slack-dialog"
      title="Disconnect Slack?"
      description={`Nobody in ${props.team} can ask any of your bots after this. The app's tokens leave the Keychain, and who could ask and the recent asks are deleted. The app stays in Slack until you remove it there.`}
      submit={{
        label: 'Disconnect',
        testId: 'disconnect-slack',
        disabled: props.acting,
        variant: 'destructive',
      }}
      onSubmit={props.onConfirm}
      onCancel={props.onCancel}
    />
  );
}
