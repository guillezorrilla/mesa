import { PR_CLIS } from '@mesa/core/browser';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { ActionDialog } from '@/components/layout/ActionDialog';
import type { Mergeable } from './mergeWords';

/** Says that the default `way` of merging the pull request is one Mesa cannot do, and leads to its page. */
export function MergeElsewhere(props: { pr: Mergeable; way: string; onClose: () => void }) {
  const { pr } = props;
  const host = PR_CLIS[pr.provider].name;
  return (
    <ActionDialog
      testId="merge-pr-dialog"
      size="medium"
      title={`Merge #${pr.number} on ${host}`}
      description={`${pr.project} merges into ${pr.base} with "${props.way}" by default, which Mesa cannot do.${
        pr.merge?.methods?.length
          ? ' The other ways it allows are in the menu beside Merge on the pull request.'
          : ''
      }`}
      finished
      submit={{ label: 'Close', testId: 'close-merge-pr', disabled: false }}
      onSubmit={props.onClose}
      onCancel={props.onClose}
    >
      <p className="text-sm">
        <ExternalLink href={pr.url}>Open it on {host}</ExternalLink>
      </p>
    </ActionDialog>
  );
}
