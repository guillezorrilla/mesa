import type { MergeMethod, PrDetail } from '@mesa/core';
import { MERGE_LABELS } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';

const CHECKS_SAY: Record<NonNullable<PrDetail['checks']> | 'none', string> = {
  passing: 'Its checks pass.',
  failing: 'Its checks are failing.',
  pending: 'Its checks are still running.',
  none: 'It has no checks.',
};

export const WHEN_READY = 'Merge when checks pass';

/**
 * Asks before the PR is merged with `method`, or with `auto` once GitHub finds it ready, naming the
 * checks' state; with failing checks the confirm is the `yes` core asks for. It closes once
 * `onMerge` is through.
 */
export function MergeDialog(props: {
  pr: Pick<PrDetail, 'number' | 'checks'>;
  method: MergeMethod;
  auto?: boolean;
  onMerge: (yes: boolean) => Promise<void>;
  onClose: () => void;
}) {
  const { pr, auto } = props;
  const [merging, setMerging] = useState(false);
  const failing = pr.checks === 'failing';
  const label = auto ? WHEN_READY : MERGE_LABELS[props.method];
  const merge = async () => {
    setMerging(true);
    await props.onMerge(failing);
    setMerging(false);
    props.onClose();
  };
  return (
    <ActionDialog
      testId="merge-pr-dialog"
      title={`${label} #${pr.number}?`}
      description={`${CHECKS_SAY[pr.checks ?? 'none']} ${
        auto
          ? `GitHub merges it (${MERGE_LABELS[props.method]}) once its required checks and reviews pass.`
          : 'Mesa merges through gh, never past branch protection.'
      }`}
      submit={{
        label: failing ? 'Merge anyway' : label,
        testId: 'confirm-merge-pr',
        disabled: merging,
        ...(failing ? { variant: 'destructive' as const } : {}),
      }}
      onSubmit={() => void merge()}
      onCancel={props.onClose}
    />
  );
}
