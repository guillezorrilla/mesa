import type { PrDetail, PrRow } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { useCommand } from '@/lib/calls/useCommand';
import { hasMoved } from '../pullRequest/threads/threadPlace';
import { MergeDialog } from './MergeDialog';
import { useMerge } from './useMerge';

/** Merges a pull request that is ready, the way its repository does by default, once confirmed. */
export function MergeStep(props: {
  pr: PrRow;
  variant: 'default' | 'outline';
  /** Reads the list again. */
  onChanged: () => Promise<void>;
}) {
  const [asking, setAsking] = useState(false);
  return (
    <>
      <Button
        size="sm"
        variant={props.variant}
        className="min-w-28"
        data-testid="step-merge"
        onClick={() => setAsking(true)}
      >
        Merge
      </Button>
      {asking && (
        <AskToMerge pr={props.pr} onChanged={props.onChanged} onClose={() => setAsking(false)} />
      )}
    </>
  );
}

/** Why the row's word that it is ready no longer holds, if so. */
function notNow(row: PrRow, pr: PrDetail) {
  if (pr.mayMerge === false)
    return `You may not merge in ${row.project}, so someone who may has to.`;
  if (hasMoved(row.headSha, pr.headSha))
    return 'It has new commits since this list was read. Open it to see them before you merge.';
  return undefined;
}

/** Reads what the list does not have, how it is merged and what blocks it, then asks. */
function AskToMerge(props: { pr: PrRow; onChanged: () => Promise<void>; onClose: () => void }) {
  const { pr: row, onChanged, onClose } = props;
  const { project, number } = row;
  const show = useCommand('prs.show', { project, number });
  const merge = useMerge(row, onChanged);
  const pr = show.busy || show.error ? undefined : show.data;
  const why = pr && notNow(row, pr);
  if (!pr || why)
    return (
      <ActionDialog
        testId="merge-pr-dialog"
        size="medium"
        title={`Merge #${number}?`}
        description={why ?? show.error?.message ?? 'Reading how it is merged...'}
        submit={{ label: 'Merge', testId: 'confirm-merge-pr', disabled: true }}
        onSubmit={() => undefined}
        onCancel={() => {
          onClose();
          // The row is out of date.
          if (why) void onChanged();
        }}
      />
    );
  const method = pr.merge?.method ?? undefined;
  return (
    <MergeDialog
      pr={pr}
      method={method}
      onMerge={(confirmed) => merge({ ...confirmed, method })}
      onClose={onClose}
    />
  );
}
