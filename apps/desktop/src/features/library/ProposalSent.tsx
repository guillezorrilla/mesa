import { ActionDialog } from '@/components/ActionDialog';
import { ExternalLink } from '@/components/ExternalLink';

/** What a person sent to the company's library, as the pull request it is now. */
export function ProposalSent(props: {
  sent: { number: number; url: string };
  testId: string;
  description: string;
  onClose: () => void;
}) {
  const { sent, testId, description, onClose } = props;
  return (
    <ActionDialog
      testId={testId}
      title={`Pull request ${sent.number} is open`}
      description={description}
      finished
      submit={{ label: 'Done', testId: `${testId}-done`, disabled: false }}
      onSubmit={onClose}
      onCancel={onClose}
    >
      <ExternalLink href={sent.url}>{sent.url}</ExternalLink>
    </ActionDialog>
  );
}
