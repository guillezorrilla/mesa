import type { PrDetail, PrDraft } from '@mesa/core';
import { PR_CLIS } from '@mesa/core/browser';
import { ActionDialog } from '@/components/layout/ActionDialog';

/** Asks before a draft, or what an agent found, is deleted: there is no undo. */
export function DiscardDialog(props: {
  pr: PrDetail;
  draft: PrDraft;
  onDiscard: () => void;
  onCancel: () => void;
}) {
  const { pr, draft } = props;
  const what = draft.finding ? 'finding' : 'draft';
  // One held back has no copy on the provider.
  const where = pr.heldBack.some(({ id }) => id === draft.id)
    ? ''
    : ` on ${PR_CLIS[pr.provider].name}`;
  return (
    <ActionDialog
      testId="discard-draft-dialog"
      title={`Discard this ${what}?`}
      description={`It is deleted${where} and cannot be restored.`}
      submit={{
        label: `Discard ${what}`,
        testId: 'confirm-discard-draft',
        disabled: false,
        variant: 'destructive',
      }}
      onSubmit={props.onDiscard}
      onCancel={props.onCancel}
    />
  );
}
