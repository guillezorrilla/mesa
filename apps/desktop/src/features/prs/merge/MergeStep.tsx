import type { PrRow } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { MergeDialog } from './MergeDialog';

/** Merges a pull request that is ready, the way its repository does by default, once confirmed. */
export function MergeStep(props: {
  pr: PrRow;
  variant: 'default' | 'outline';
  onMerged: () => Promise<void>;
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
        <AskToMerge pr={props.pr} onMerged={props.onMerged} onClose={() => setAsking(false)} />
      )}
    </>
  );
}

/** Reads what the list does not have, how it is merged and what blocks it, then asks. */
function AskToMerge(props: { pr: PrRow; onMerged: () => Promise<void>; onClose: () => void }) {
  const { project, number, headSha } = props.pr;
  const run = useRun();
  const show = useCommand('prs.show', { project, number });
  const pr = show.busy || show.error ? undefined : show.data;
  if (!pr || pr.mayMerge === false)
    return (
      <ActionDialog
        testId="merge-pr-dialog"
        size="wide"
        title={`Merge #${number}?`}
        description={
          pr
            ? `You may not merge in ${project}, so someone who may has to.`
            : (show.error?.message ?? 'Reading how it is merged...')
        }
        submit={{ label: 'Merge', testId: 'confirm-merge-pr', disabled: true }}
        onSubmit={() => undefined}
        onCancel={props.onClose}
      />
    );
  const method = pr.merge?.method ?? undefined;
  return (
    <MergeDialog
      pr={pr}
      method={method}
      // The list said it is ready at this one.
      head={headSha ?? undefined}
      onMerge={async ({ yes, head }) => {
        const done = await run('prs.merge', {
          project,
          number,
          method,
          head,
          ...(yes ? { yes } : {}),
        });
        if (done) await props.onMerged();
      }}
      onClose={props.onClose}
    />
  );
}
